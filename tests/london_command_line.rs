// Declare the shared helpers - Purpose: Reuse the stand-in disk
mod common;
// Import the helpers - Purpose: Run commands against the stand-in
use common::{run_program, stand_in_with};
// Import the JSON value - Purpose: Read reports
use serde_json::{json, Value};

// Define a function called consistent_claim - Purpose: A claim with all provenance whose numbers agree
fn consistent_claim() -> Value {
    // Return the claim - Purpose: Invented numbers, not emission factors
    json!({"claim": {"total_energy": {"value": 100, "unit": "kWh"}, "emissions": {"value": 50, "unit": "kgCO2eq"},
        // Intensity and provenance - Purpose: The source is invented text
        "carbon_intensity": {"value": 0.5, "unit": "kgCO2eq/kWh", "source": "grid operator table"}, "method": "wattmeter", "hardware": "one accelerator",
        // The window - Purpose: One day
        "time_window": {"start": "2026-01-01 00:00:00", "end": "2026-01-02 00:00:00"}}})
}

// Define a function called check_claim with a claim - Purpose: Run check on one claim and parse the report
fn check_claim(claim: &Value) -> (i32, Value) {
    // Build the disk - Purpose: Only the claim exists
    let storage = stand_in_with(&[("claim.json", &claim.to_string())]);
    // Run the command - Purpose: The documented form
    let (code, output, error) = run_program(&storage, &["check", "--claim", "claim.json"]);
    // Parse the report - Purpose: Assert on fields
    (code, serde_json::from_str(&output).unwrap_or_else(|_| panic!("no report: {error}")))
}

// Define a function called status_of with a report and a name - Purpose: Find the status of one check
fn status_of(report: &Value, name: &str) -> String {
    // Search the checks - Purpose: Names are unique
    report["checks"].as_array().unwrap().iter().find(|check| check["name"] == name).map(|check| check["status"].as_str().unwrap().to_string()).unwrap_or_default()
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: A consistent claim succeeds and the program only reads the claim
fn test_consistent_claim_succeeds_and_reads_only_the_claim() {
    // Build the disk - Purpose: One file
    let storage = stand_in_with(&[("claim.json", &consistent_claim().to_string())]);
    // Run the command - Purpose: Default options
    let (code, output, _) = run_program(&storage, &["check", "--claim", "claim.json"]);
    // Check success - Purpose: Exit code zero
    assert_eq!(code, 0, "{output}");
    // Check the diary - Purpose: Nothing else was touched
    assert_eq!(*storage.diary.borrow(), vec!["read claim.json".to_string()]);
    // Check the honesty statement - Purpose: Consistency is not truth
    assert!(output.contains("does not establish that the claim is true"));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The worked example of the entry is a mismatch with the computed value shown
fn test_stated_twenty_kilograms_is_a_mismatch_with_fifty() {
    // Change the emissions - Purpose: The example from the Definition
    let mut claim = consistent_claim();
    // Set twenty - Purpose: Fifty is right
    claim["claim"]["emissions"]["value"] = json!(20);
    // Run the check - Purpose: Expect a finding
    let (code, report) = check_claim(&claim);
    // Check the code - Purpose: A finding is one
    assert_eq!(code, 1);
    // Find the check - Purpose: Inspect the numbers
    let check = report["checks"].as_array().unwrap().iter().find(|check| check["name"] == "emissions_equals_energy_times_intensity").unwrap();
    // Check the status - Purpose: It is a mismatch
    assert_eq!(check["status"], "mismatch");
    // Check the computed value - Purpose: Fifty kilograms
    assert_eq!(check["computed"].as_f64(), Some(50.0));
    // Check the difference - Purpose: Sixty percent
    assert!((check["difference_percent"].as_f64().unwrap() - 60.0).abs() < 1e-9);
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: A claim with no intensity source names it and fails
fn test_missing_intensity_source_is_named() {
    // Remove the source - Purpose: Provenance is required
    let mut claim = consistent_claim();
    // Delete the key - Purpose: Leave value and unit
    claim["claim"]["carbon_intensity"].as_object_mut().unwrap().remove("source");
    // Run the check - Purpose: Expect a finding
    let (code, report) = check_claim(&claim);
    // Check the code - Purpose: Missing scope is one
    assert_eq!(code, 1);
    // Check the name - Purpose: Exactly the missing one
    assert_eq!(report["missing_required_fields"], json!(["intensity_source"]));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Each arithmetic check fires on its own inconsistency
fn test_components_power_window_and_environment_checks() {
    // Start from the consistent claim - Purpose: Add inconsistent extras
    let mut claim = consistent_claim();
    // Add components that do not add up - Purpose: 90 against 100
    claim["claim"]["component_energies"] = json!([{"name": "gpu", "value": 80, "unit": "kWh"}, {"name": "cpu", "value": 10, "unit": "kWh"}]);
    // Add power and duration that disagree - Purpose: 2 kW times 10 h is 20 kWh
    claim["claim"]["average_power"] = json!({"value": 2000, "unit": "W"});
    // Add a duration longer than the window - Purpose: The window is one day
    claim["claim"]["duration"] = json!({"value": 2, "unit": "d"});
    // Add a disagreeing environment intensity - Purpose: 400 grams against 500
    claim["environment"] = json!({"country": "invented", "powerSourceCarbonIntensity": 400});
    // Run the check - Purpose: Several findings
    let (code, report) = check_claim(&claim);
    // Check the code - Purpose: A finding
    assert_eq!(code, 1);
    // Loop block: every expected mismatch - Purpose: Each check fired
    for name in ["component_energies_sum_to_total", "power_times_duration_equals_energy", "duration_fits_time_window", "environment_intensity_equals_claimed_intensity"] { assert_eq!(status_of(&report, name), "mismatch", "{name}"); }
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: A plain BoAmps report supplies energy, method, hardware and time window from its own fields
fn test_boamps_report_fields_are_read_and_measures_are_not_added() {
    // Build a BoAmps style report - Purpose: No claim block
    let single = json!({"measures": [{"measurementMethod": "codecarbon", "powerConsumption": 3, "measurementDuration": 60, "measurementDateTime": "2026-01-01 00:00:00", "extra": 1}],
        // Add the hardware and country - Purpose: BoAmps sections
        "infrastructure": {"components": [{"componentType": "gpu", "nbComponent": 1}]}, "environment": {"country": "invented"}});
    // Run the check - Purpose: Emissions and intensity are missing
    let (code, report) = check_claim(&single);
    // Check the code - Purpose: Missing scope
    assert_eq!(code, 1);
    // Check what is missing - Purpose: The rest came from BoAmps fields
    assert_eq!(report["missing_required_fields"], json!(["emissions", "carbon_intensity", "intensity_source"]));
    // Add a second measure - Purpose: They must not be added
    let mut double = single.clone();
    // Copy the measure - Purpose: Two entries
    double["measures"] = json!([single["measures"][0], single["measures"][0]]);
    // Run again - Purpose: Total energy becomes unknown
    let (_, report) = check_claim(&double);
    // Check total energy is missing - Purpose: No silent addition
    assert!(report["missing_required_fields"].as_array().unwrap().contains(&json!("total_energy")));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Power usage effectiveness goes where the claim says it goes
fn test_power_usage_effectiveness_is_applied_where_stated() {
    // Start consistent - Purpose: 100 kWh of computer energy
    let mut claim = consistent_claim();
    // State it as not included - Purpose: Emissions must be 100 times 1.5 times 0.5
    claim["claim"]["power_usage_effectiveness"] = json!({"value": 1.5, "included_in_total_energy": false});
    // Correct the emissions - Purpose: Seventy five
    claim["claim"]["emissions"]["value"] = json!(75);
    // Run the check - Purpose: Passes
    assert_eq!(check_claim(&claim).0, 0);
    // State it as included - Purpose: Now emissions are 50 and power times duration carries the factor
    claim["claim"]["power_usage_effectiveness"]["included_in_total_energy"] = json!(true);
    // Restore the emissions - Purpose: Fifty
    claim["claim"]["emissions"]["value"] = json!(50);
    // Add power and duration - Purpose: 100 divided by 1.5 over one hour
    claim["claim"]["average_power"] = json!({"value": 66.66666666666667, "unit": "kW"});
    // Add the duration - Purpose: One hour
    claim["claim"]["duration"] = json!({"value": 1, "unit": "h"});
    // Run the check - Purpose: Passes
    assert_eq!(check_claim(&claim).0, 0);
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Wrong units, unknown keys, repeated keys and bad options are schema errors
fn test_schema_errors_exit_two() {
    // List the bad claims - Purpose: Each breaks one rule
    let bad = [
        // Unit that is not listed - Purpose: Unit confusion
        r#"{"claim": {"emissions": {"value": 1, "unit": "kg"}}}"#,
        // Value without unit - Purpose: Units are required
        r#"{"claim": {"emissions": {"value": 1}}}"#,
        // Misspelled claim key - Purpose: Typing mistakes
        r#"{"claim": {"emisions": {"value": 1, "unit": "kgCO2eq"}}}"#,
        // Unknown section - Purpose: Typing mistakes
        r#"{"clame": {}}"#,
        // Repeated key - Purpose: Ambiguous document
        r#"{"claim": {}, "claim": {}}"#,
        // Negative value - Purpose: Out of range
        r#"{"claim": {"total_energy": {"value": -1, "unit": "kWh"}}}"#,
        // Number written as text - Purpose: Wrong type
        r#"{"claim": {"total_energy": {"value": "1", "unit": "kWh"}}}"#,
        // Intensity without unit - Purpose: Units are required
        r#"{"claim": {"carbon_intensity": {"value": 1}}}"#,
        // Overhead below one - Purpose: Impossible
        r#"{"claim": {"power_usage_effectiveness": {"value": 0.5, "included_in_total_energy": true}}}"#,
        // Unreadable time - Purpose: Fixed form
        r#"{"claim": {"time_window": {"start": "yesterday", "end": "2026-01-01 00:00:00"}}}"#,
        // Measures not a list - Purpose: Wrong shape
        r#"{"measures": {}}"#,
        // Document not an object - Purpose: Wrong shape
        r#"[]"#,
    ];
    // Loop block: each must be refused - Purpose: Exit code two
    for text in bad { assert_eq!(run_program(&stand_in_with(&[("claim.json", text)]), &["check", "--claim", "claim.json"]).0, 2, "{text}"); }
    // Build a good disk - Purpose: Now break the options
    let storage = stand_in_with(&[("claim.json", "{}")]);
    // Negative tolerance - Purpose: Refused
    assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--tolerance_percent=-1"]).0, 2);
    // Not a number tolerance - Purpose: Refused
    assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--tolerance_percent", "NaN"]).0, 2);
    // Missing claim option - Purpose: Refused
    assert_eq!(run_program(&storage, &["check"]).0, 2);
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Missing, oversized and malformed files exit three
fn test_unreadable_input_exits_three() {
    // Build an oversized file - Purpose: Over one mebibyte
    let huge = format!("{{\"header\": \"{}\"}}", "a".repeat(1_100_000));
    // Build the disk - Purpose: Bad files
    let storage = stand_in_with(&[("huge.json", &huge), ("broken.json", "{"), ("deep.json", &"[".repeat(100_000))]);
    // Loop block: each is unreadable - Purpose: Exit code three
    for name in ["absent.json", "huge.json", "broken.json", "deep.json"] { assert_eq!(run_program(&storage, &["check", "--claim", name]).0, 3, "{name}"); }
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The user's flagged values raise a warning without changing the exit code, and none ship
fn test_flagged_intensity_values_come_only_from_the_user() {
    // Build the fields file - Purpose: An invented value with a source
    let fields = json!({"required_fields": ["emissions"], "flagged_intensity_values": [{"label": "invented fallback", "value": 500, "unit": "gCO2eq/kWh", "source": "invented for a test"}]});
    // Build the disk - Purpose: Claim and fields
    let storage = stand_in_with(&[("claim.json", &consistent_claim().to_string()), ("fields.json", &fields.to_string())]);
    // Run with the file - Purpose: Expect flags
    let (code, output, _) = run_program(&storage, &["check", "--claim", "claim.json", "--required_fields", "fields.json"]);
    // Parse the report - Purpose: Read the flags
    let report: Value = serde_json::from_str(&output).unwrap();
    // Check success - Purpose: A flag is a warning
    assert_eq!(code, 0);
    // Check both kinds - Purpose: Stated and implied
    assert_eq!(report["flags"].as_array().unwrap().iter().map(|flag| flag["matched"].as_str().unwrap()).collect::<Vec<_>>(), vec!["stated", "implied"]);
    // Run without the file - Purpose: No built-in value
    let (_, report) = check_claim(&consistent_claim());
    // Check there is no flag - Purpose: Nothing ships as fact
    assert_eq!(report["flags"], json!([]));
    // Check the gap is said - Purpose: The check did not run
    assert!(report["scope_gaps"].to_string().contains("no flagged intensity value"));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Tracker rows are summed and compared with the claim
fn test_tracker_rows_are_checked_against_the_claim() {
    // Build matching rows - Purpose: They sum to 100 and 50
    let good = "run_id,energy_consumed,emissions,cpu_energy,gpu_energy,ram_energy\na,60,30,10,45,5\nb,40,20,10,25,5\n";
    // Build rows that disagree - Purpose: Wrong component and wrong sum
    let bad = "run_id,energy_consumed,emissions,cpu_energy,gpu_energy,ram_energy\na,60,30,10,45,1\n";
    // Build the disk - Purpose: All files
    let storage = stand_in_with(&[("claim.json", &consistent_claim().to_string()), ("good.csv", good), ("bad.csv", bad), ("twice.csv", "run_id,energy_consumed,emissions\na,1,1\na,1,1\n"), ("short.csv", "energy_consumed\n1\n"), ("empty.csv", "energy_consumed,emissions\n"), ("ragged.csv", "energy_consumed,emissions\n1\n")]);
    // Run the good rows - Purpose: Success
    assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--tracker_csv", "good.csv"]).0, 0);
    // Run the bad rows - Purpose: Findings
    let (code, output, _) = run_program(&storage, &["check", "--claim", "claim.json", "--tracker_csv", "bad.csv"]);
    // Check the code - Purpose: A finding
    assert_eq!(code, 1);
    // Parse the report - Purpose: Read the checks
    let report: Value = serde_json::from_str(&output).unwrap();
    // Loop block: the three tracker checks - Purpose: All mismatch
    for name in ["tracker_components_sum_to_row_energy", "tracker_energy_sum_equals_claimed_energy", "tracker_emissions_sum_equals_claimed_emissions"] { assert_eq!(status_of(&report, name), "mismatch", "{name}"); }
    // Loop block: broken tables are schema errors - Purpose: Exit code two
    for name in ["twice.csv", "short.csv", "empty.csv"] { assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--tracker_csv", name]).0, 2, "{name}"); }
    // A ragged row is not valid CSV - Purpose: Exit code three
    assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--tracker_csv", "ragged.csv"]).0, 3);
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The report file is written through storage, the text form reads well, and validate works
fn test_report_file_text_output_and_validate() {
    // Build the disk - Purpose: Claim and fields
    let storage = stand_in_with(&[("claim.json", &consistent_claim().to_string()), ("fields.json", r#"{"required_fields": ["method"]}"#), ("bad.json", r#"{"required_fields": ["colour"]}"#), ("both.json", r#"{"required_fields": ["method"], "optional_fields": ["method"]}"#), ("nosource.json", r#"{"required_fields": [], "flagged_intensity_values": [{"label": "x", "value": 1, "unit": "gCO2eq/kWh", "source": ""}]}"#)]);
    // Write the report to a file - Purpose: Standard output stays empty
    let (code, output, _) = run_program(&storage, &["check", "--claim", "claim.json", "--report_file", "findings.json"]);
    // Check success and silence - Purpose: The file carries the report
    assert_eq!((code, output.as_str()), (0, ""));
    // Check the write - Purpose: Through the adapter
    assert!(storage.files.borrow().contains_key("findings.json"));
    // Ask for text - Purpose: The human form
    let (_, output, _) = run_program(&storage, &["check", "--claim", "claim.json", "--output_format", "text"]);
    // Check the text - Purpose: Status line present
    assert!(output.contains("status: consistent"), "{output}");
    // Validate the good file - Purpose: Success
    assert_eq!(run_program(&storage, &["validate", "--required_fields", "fields.json"]).0, 0);
    // Loop block: bad field files - Purpose: Exit code two
    for name in ["bad.json", "both.json", "nosource.json"] { assert_eq!(run_program(&storage, &["validate", "--required_fields", name]).0, 2, "{name}"); }
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: A window with one end states nothing checkable and is refused
fn test_time_window_with_one_end_is_refused() {
    // Build the disk - Purpose: Only a start
    let storage = stand_in_with(&[("claim.json", r#"{"claim": {"time_window": {"start": "2026-01-01 00:00:00"}}}"#)]);
    // Run the check - Purpose: Schema error
    assert_eq!(run_program(&storage, &["check", "--claim", "claim.json"]).0, 2);
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The report never overwrites one of the inputs
fn test_report_file_never_overwrites_an_input() {
    // Build the disk - Purpose: All three inputs
    let storage = stand_in_with(&[("claim.json", &consistent_claim().to_string()), ("fields.json", r#"{"required_fields": []}"#), ("rows.csv", "energy_consumed,emissions\n100,50\n")]);
    // Loop block: each input named as the report - Purpose: All refused with code two
    for name in ["claim.json", "fields.json", "rows.csv"] { assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--required_fields", "fields.json", "--tracker_csv", "rows.csv", "--report_file", name]).0, 2, "{name}"); }
    // Check nothing was written - Purpose: Inputs stay as they were
    assert!(!storage.diary.borrow().iter().any(|line| line.starts_with("write")));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The window check is a limit, so it reports no percentage difference
fn test_window_check_reports_no_difference_percentage() {
    // Start consistent - Purpose: Add a duration shorter than the one day window
    let mut claim = consistent_claim();
    // Add one hour - Purpose: It fits
    claim["claim"]["duration"] = json!({"value": 1, "unit": "h"});
    // Run the check - Purpose: Passes
    let (_, report) = check_claim(&claim);
    // Find the entry - Purpose: Inspect it
    let check = report["checks"].as_array().unwrap().iter().find(|check| check["name"] == "duration_fits_time_window").unwrap();
    // Check the status and the absent percentage - Purpose: No misleading number
    assert_eq!((check["status"].as_str(), check["difference_percent"].is_null()), (Some("passed"), true));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The tracker row limit holds
fn test_tracker_row_limit() {
    // Build one row too many - Purpose: 100001 data rows
    let rows = format!("energy_consumed,emissions\n{}", "1,1\n".repeat(100_001));
    // Build the disk - Purpose: Claim and rows
    let storage = stand_in_with(&[("claim.json", "{}"), ("rows.csv", &rows)]);
    // Run the check - Purpose: Unreadable input
    assert_eq!(run_program(&storage, &["check", "--claim", "claim.json", "--tracker_csv", "rows.csv"]).0, 3);
}
