// Import the claim types - Purpose: The input
use crate::claim::{Claim, Measure};
// Import the flag detector - Purpose: Warnings
use crate::fallback_detector::{fallback_detector_find, Flag};
// Import the fields - Purpose: What must be stated
use crate::required_fields::RequiredFields;
// Import the tracker rows - Purpose: The optional second input
use crate::tracker_table::TrackerRow;
// Import the serializer - Purpose: The report is JSON
use serde::Serialize;

// Define the honesty statement - Purpose: Every report carries it
pub const STATEMENT: &str = "This report checks arithmetic consistency and stated provenance. It does not measure power and does not establish that the claim is true.";

// Define the structure called Check - Purpose: One check and its numbers
#[derive(Serialize, Debug)]
// Define the fields - Purpose: Enough to recompute by hand
pub struct Check { pub name: String, pub status: String, pub unit: String, pub stated: Option<f64>, pub computed: Option<f64>, pub difference_percent: Option<f64>, pub detail: String }

// Define the structure called Report - Purpose: The whole answer
#[derive(Serialize, Debug)]
// Define the fields - Purpose: In the order they are written
pub struct Report {
    // Field of the tool name - Purpose: Say who wrote the report
    pub tool: String,
    // Field of the version - Purpose: Say which rules applied
    pub tool_version: String,
    // Field of the claim location - Purpose: Say what was checked
    pub claim_location: String,
    // Field of the tolerance - Purpose: Say how strict
    pub tolerance_percent: f64,
    // Field of the status - Purpose: consistent or finding
    pub status: String,
    // Field of the statement - Purpose: Consistency is not truth
    pub statement: String,
    // Field of required names - Purpose: What was demanded
    pub required_fields: Vec<String>,
    // Field of missing names - Purpose: Findings
    pub missing_required_fields: Vec<String>,
    // Field of checks - Purpose: The arithmetic
    pub checks: Vec<Check>,
    // Field of flags - Purpose: Warnings
    pub flags: Vec<Flag>,
    // Field of gaps - Purpose: What could not be checked
    pub scope_gaps: Vec<String>,
}

// Define a function called verification_compare with a stated value, a computed value and a tolerance - Purpose: The one rule for agreement
pub fn verification_compare(stated: f64, computed: f64, tolerance_percent: f64) -> bool {
    // Conditional block: computed zero - Purpose: Only zero agrees with zero
    if computed == 0.0 { return stated == 0.0; }
    // Compare the percentage difference - Purpose: Inclusive, with room for binary rounding
    (stated - computed).abs() / computed.abs() * 100.0 <= tolerance_percent + 1e-9
}

// Define a function called verification_entry with a name, unit, pass flag, stated, computed and detail - Purpose: Build one passed or mismatch entry
fn verification_entry(name: &str, unit: &str, passed: bool, stated: f64, computed: f64, detail: &str) -> Check {
    // Work out the difference - Purpose: Absent when computed is zero
    let difference = (computed != 0.0).then(|| (stated - computed).abs() / computed.abs() * 100.0);
    // Build the entry - Purpose: With its numbers
    Check { name: name.into(), status: if passed { "passed" } else { "mismatch" }.into(), unit: unit.into(), stated: Some(stated), computed: Some(computed), difference_percent: difference, detail: detail.into() }
}

// Define a function called verification_pair with a name, unit, optional stated and computed values, a detail and a tolerance - Purpose: Compare when both exist, otherwise say skipped
fn verification_pair(name: &str, unit: &str, stated: Option<f64>, computed: Option<f64>, detail: &str, tolerance: f64) -> Check {
    // Conditional block: choose by what exists - Purpose: A check that cannot run is never a pass
    match (stated, computed) {
        // Arm for both - Purpose: Compare
        (Some(stated), Some(computed)) => verification_entry(name, unit, verification_compare(stated, computed, tolerance), stated, computed, detail),
        // Arm for a missing input - Purpose: Skipped with the reason
        _ => Check { name: name.into(), status: "skipped".into(), unit: unit.into(), stated, computed, difference_percent: None, detail: format!("not all inputs are stated; {detail}") },
    }
}

// Define a function called verification_verify with a claim, fields, optional rows, a tolerance and a location - Purpose: Run every rule and build the report
pub fn verification_verify(claim: &Claim, fields: &RequiredFields, rows: Option<&[TrackerRow]>, tolerance_percent: f64, claim_location: &str) -> Report {
    // Take the single measure when there is exactly one - Purpose: Several measures are never added
    let single: Option<&Measure> = if claim.measures.len() == 1 { claim.measures.first() } else { None };
    // Read the measure energy and duration - Purpose: Fallback sources
    let (measure_energy, measure_duration) = (single.and_then(|measure| measure.power_consumption), single.and_then(|measure| measure.duration));
    // Resolve energy, duration and intensity - Purpose: The claim block comes first
    let (energy, duration, intensity) = (claim.total_energy.or(measure_energy), claim.duration.or(measure_duration), claim.carbon_intensity.or(claim.environment_intensity));
    // Define whether a field is stated - Purpose: One rule per name
    let stated = |name: &str| match name {
        // Arms for numbers - Purpose: Resolved values
        "total_energy" => energy.is_some(), "emissions" => claim.emissions.is_some(), "carbon_intensity" => intensity.is_some(), "duration" => duration.is_some(), "average_power" => claim.average_power.is_some(),
        // Arms for provenance - Purpose: Either source counts
        "intensity_source" => claim.intensity_source.is_some(), "method" => claim.method.is_some() || claim.measures.iter().any(|measure| measure.method.is_some()), "hardware" => claim.hardware.is_some() || claim.has_components,
        // Arm for the window - Purpose: Stated directly or through one dated measure
        "time_window" => claim.time_window.is_some() || (single.is_some_and(|measure| measure.date_time.is_some()) && measure_duration.is_some()),
        // Arms for the rest - Purpose: Optional details
        "location" => claim.has_location, "component_energies" => claim.component_energies.is_some(), "power_usage_effectiveness" => claim.power_usage_effectiveness.is_some(), _ => false,
    };
    // List the missing required fields - Purpose: Findings
    let missing: Vec<String> = fields.required.iter().filter(|name| !stated(name)).cloned().collect();
    // List the missing optional fields - Purpose: Gaps, not errors
    let mut gaps: Vec<String> = fields.optional.iter().filter(|name| !stated(name)).map(|name| format!("optional field not stated: {name}")).collect();
    // Conditional block: several measures without a stated total - Purpose: Explain why energy is unknown
    if claim.measures.len() > 1 && claim.total_energy.is_none() { gaps.push("several measures are stated and they are not added together; state claim.total_energy".into()); }
    // Split the overhead into the emissions factor and the power factor - Purpose: It applies on one side only
    let (emissions_factor, power_factor) = match claim.power_usage_effectiveness { Some((factor, false)) => (factor, 1.0), Some((factor, true)) => (1.0, factor), None => (1.0, 1.0) };
    // Sum the component energies - Purpose: For the total check
    let component_sum = claim.component_energies.as_ref().map(|parts| parts.iter().sum::<f64>());
    // Run the plain checks - Purpose: Each compares a stated with a computed value
    let mut checks = vec![
        // Emissions against energy times intensity - Purpose: The central product
        verification_pair("emissions_equals_energy_times_intensity", "kgCO2eq", claim.emissions, energy.zip(intensity).map(|(energy, intensity)| energy * intensity * emissions_factor), "stated emissions against energy times intensity, times any power usage effectiveness not included in the energy", tolerance_percent),
        // Component energies against the total - Purpose: The parts must add up
        verification_pair("component_energies_sum_to_total", "kWh", component_sum, energy, "the sum of the component energies against the total energy", tolerance_percent),
        // Total energy against power times time - Purpose: A second route to the energy
        verification_pair("power_times_duration_equals_energy", "kWh", energy, claim.average_power.zip(duration).map(|(power, seconds)| power * seconds / 3600.0 * power_factor), "stated total energy against average power times duration, times any power usage effectiveness included in the energy", tolerance_percent),
        // Claimed energy against the measure - Purpose: The claim must agree with its own evidence
        verification_pair("measure_energy_equals_claimed_energy", "kWh", claim.total_energy, measure_energy, "claim.total_energy against the powerConsumption of the single measure", tolerance_percent),
        // Claimed duration against the measure - Purpose: Same for time
        verification_pair("measure_duration_equals_claimed_duration", "s", claim.duration, measure_duration, "claim.duration against the measurementDuration of the single measure", tolerance_percent),
        // The two intensities - Purpose: One claim may not state two
        verification_pair("environment_intensity_equals_claimed_intensity", "kgCO2eq/kWh", claim.carbon_intensity, claim.environment_intensity, "claim.carbon_intensity against environment.powerSourceCarbonIntensity", tolerance_percent),
    ];
    // Conditional block: the window check - Purpose: It is a limit, not an equality
    checks.push(match (duration, claim.time_window) {
        // Arm for both - Purpose: The duration must fit and the window must run forward
        (Some(seconds), Some((start, end))) => {
            // Find the window length - Purpose: In seconds
            let window = (end - start) as f64;
            // Build the entry - Purpose: Longer than the window by more than the tolerance fails
            let entry = verification_entry("duration_fits_time_window", "s", end >= start && seconds <= window * (1.0 + tolerance_percent / 100.0), seconds, window, "the duration against the length of claim.time_window");
            // Drop the percentage - Purpose: A limit has no difference to report
            Check { difference_percent: None, ..entry }
        }
        // Arm for a missing input - Purpose: Skipped
        _ => verification_pair("duration_fits_time_window", "s", duration, None, "a duration and claim.time_window are needed", tolerance_percent),
    });
    // Gather the intensities to look for flagged values - Purpose: Stated first
    let mut candidates: Vec<(&str, f64)> = intensity.map(|value| ("stated", value)).into_iter().collect();
    // Conditional block: the implied intensity - Purpose: Emissions divided by energy times the overhead
    if let (Some(emissions), Some(energy)) = (claim.emissions, energy) && energy > 0.0 { candidates.push(("implied", emissions / (energy * emissions_factor))); }
    // Conditional block: tracker rows were given - Purpose: Three more checks
    if let Some(rows) = rows {
        // Find the rows whose parts do not add up - Purpose: Keep the first
        let failing: Vec<(usize, &TrackerRow)> = rows.iter().enumerate().filter(|(_, row)| row.components.is_some_and(|sum| !verification_compare(sum, row.energy, tolerance_percent))).collect();
        // Conditional block: describe the row check - Purpose: One entry for all rows
        checks.push(match (failing.first(), rows[0].components) {
            // Arm for a failing row - Purpose: Show it and count them
            (Some((index, row)), _) => verification_entry("tracker_components_sum_to_row_energy", "kWh", false, row.components.unwrap_or(0.0), row.energy, &format!("{} of {} rows fail; the first is data row {}", failing.len(), rows.len(), index + 1)),
            // Arm for all rows passing - Purpose: Say how many
            (None, Some(_)) => Check { name: "tracker_components_sum_to_row_energy".into(), status: "passed".into(), unit: "kWh".into(), stated: None, computed: None, difference_percent: None, detail: format!("all {} rows pass", rows.len()) },
            // Arm for no part columns - Purpose: Skipped
            (None, None) => verification_pair("tracker_components_sum_to_row_energy", "kWh", None, None, "cpu_energy, gpu_energy and ram_energy columns are needed", tolerance_percent),
        });
        // Sum both columns - Purpose: Every row counts
        let (energy_sum, emissions_sum) = rows.iter().fold((0.0, 0.0), |(energy, emissions), row| (energy + row.energy, emissions + row.emissions));
        // Compare the energy sum - Purpose: Claim against tracker
        checks.push(verification_pair("tracker_energy_sum_equals_claimed_energy", "kWh", energy, Some(energy_sum), "stated total energy against the sum of the tracker rows", tolerance_percent));
        // Compare the emissions sum - Purpose: Claim against tracker
        checks.push(verification_pair("tracker_emissions_sum_equals_claimed_emissions", "kgCO2eq", claim.emissions, Some(emissions_sum), "stated emissions against the sum of the tracker rows", tolerance_percent));
        // Add the implied intensity of each row - Purpose: Trackers carry no intensity column
        candidates.extend(rows.iter().filter(|row| row.energy > 0.0).map(|row| ("tracker_row", row.emissions / row.energy)));
    }
    // List the skipped checks among the gaps - Purpose: Never silent
    gaps.extend(checks.iter().filter(|check| check.status == "skipped").map(|check| format!("check did not run: {}", check.name)));
    // Conditional block: nothing to flag against - Purpose: Say the check did not run
    if fields.flagged.is_empty() { gaps.push("no flagged intensity value was supplied, so no tracker fallback value was looked for".into()); }
    // Decide the status - Purpose: A missing field or a mismatch is a finding
    let status = if missing.is_empty() && checks.iter().all(|check| check.status != "mismatch") { "consistent" } else { "finding" };
    // Build the report - Purpose: The answer
    Report { tool: "emissions_report_verifier".into(), tool_version: env!("CARGO_PKG_VERSION").into(), claim_location: claim_location.into(), tolerance_percent, status: status.into(), statement: STATEMENT.into(), required_fields: fields.required.clone(), missing_required_fields: missing, flags: fallback_detector_find(&candidates, &fields.flagged), checks, scope_gaps: gaps }
}
