// Import the flagged value type - Purpose: The user's list
use crate::required_fields::FlaggedValue;
// Import the serializer - Purpose: Flags appear in the report
use serde::Serialize;

// Define how close a match must be - Purpose: One tenth of one percent allows rounding only
pub const FLAGGED_MATCH_FRACTION: f64 = 0.001;

// Define the structure called Flag - Purpose: One warning
#[derive(Serialize, Debug)]
// Define the fields - Purpose: Which value, from where, and how it matched
pub struct Flag { pub name: String, pub label: String, pub source: String, pub intensity: f64, pub unit: String, pub matched: String }

// Define a function called fallback_detector_find with candidates and flagged values - Purpose: One flag per value and kind of match
pub fn fallback_detector_find(candidates: &[(&str, f64)], flagged: &[FlaggedValue]) -> Vec<Flag> {
    // Create the list - Purpose: Collect flags
    let mut flags: Vec<Flag> = Vec::new();
    // Loop block: for each value, look at every candidate - Purpose: File order then candidate order
    for value in flagged {
        // Loop block: for each candidate that matches - Purpose: Stated, implied or a tracker row
        for (kind, intensity) in candidates.iter().filter(|(_, intensity)| (intensity - value.intensity).abs() <= value.intensity * FLAGGED_MATCH_FRACTION) {
            // Conditional block: already flagged this way - Purpose: Many rows give one flag
            if flags.iter().any(|flag| flag.label == value.label && flag.source == value.source && flag.matched == *kind) { continue; }
            // Keep the flag - Purpose: Name the value and its source
            flags.push(Flag { name: "flagged_intensity_value".into(), label: value.label.clone(), source: value.source.clone(), intensity: *intensity, unit: "kgCO2eq/kWh".into(), matched: kind.to_string() });
        }
    }
    // Return the flags - Purpose: Warnings only
    flags
}
