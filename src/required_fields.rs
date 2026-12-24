// Import the claim helpers - Purpose: The same shape checks as the claim file
use crate::claim::{claim_converted, claim_keys, claim_list, claim_object, claim_text};
// Import the error helpers - Purpose: Rule breaks are schema errors
use crate::error_model::{error_model_schema, Outcome};
// Import the unit kinds - Purpose: Flagged values are intensities
use crate::unit_table::UnitKind;
// Import the JSON value - Purpose: The parsed document
use serde_json::Value;

// Define the field names - Purpose: The only names a fields file may use
pub const FIELD_NAMES: [&str; 12] = ["total_energy", "emissions", "carbon_intensity", "intensity_source", "method", "hardware", "time_window", "location", "duration", "average_power", "component_energies", "power_usage_effectiveness"];

// Define the structure called FlaggedValue - Purpose: One intensity the user wants pointed out
#[derive(Debug)]
// Define the fields - Purpose: In kilograms per kWh, with its label and source
pub struct FlaggedValue { pub label: String, pub intensity: f64, pub source: String }

// Define the structure called RequiredFields - Purpose: What must be stated, what may be, and what to flag
#[derive(Debug)]
// Define the fields - Purpose: Read from a file or built in
pub struct RequiredFields { pub required: Vec<String>, pub optional: Vec<String>, pub flagged: Vec<FlaggedValue> }

// Implement the default - Purpose: Used when no file is given
impl Default for RequiredFields {
    // Define the default lists - Purpose: The first seven names are required, the rest optional, and nothing is flagged
    fn default() -> RequiredFields {
        // Build from the name list - Purpose: One source of truth
        RequiredFields { required: FIELD_NAMES[..7].iter().map(|name| name.to_string()).collect(), optional: FIELD_NAMES[7..].iter().map(|name| name.to_string()).collect(), flagged: Vec::new() }
    }
}

// Define a function called required_fields_parse with a document - Purpose: Read and validate a fields file
pub fn required_fields_parse(document: &Value) -> Outcome<RequiredFields> {
    // Demand an object - Purpose: The file is one object
    let top = claim_object(document, "the fields file")?;
    // Refuse unknown keys - Purpose: Catch mistakes
    claim_keys(top, &["required_fields", "optional_fields", "flagged_intensity_values"], "the fields file")?;
    // Demand the required list - Purpose: The point of the file
    if !top.contains_key("required_fields") { return Err(error_model_schema("the fields file needs required_fields")); }
    // Create the empty result - Purpose: Fill it next
    let mut fields = RequiredFields { required: Vec::new(), optional: Vec::new(), flagged: Vec::new() };
    // Loop block: for both lists, read the names - Purpose: Same rules
    for (key, is_required) in [("required_fields", true), ("optional_fields", false)] {
        // Conditional block: absent optional list - Purpose: Nothing to read
        let Some(value) = top.get(key) else { continue };
        // Loop block: for each name, check and keep it - Purpose: Known and listed once
        for entry in claim_list(value, key)? {
            // Demand a known name - Purpose: Refuse others
            let name = entry.as_str().filter(|name| FIELD_NAMES.contains(name)).ok_or_else(|| error_model_schema(&format!("{key} holds an unknown field name: {entry}")))?;
            // Conditional block: listed already - Purpose: Refuse
            if fields.required.iter().chain(&fields.optional).any(|seen| seen == name) { return Err(error_model_schema(&format!("the field {name} is listed twice"))); }
            // Keep it in its list - Purpose: Order of the file
            if is_required { fields.required.push(name.to_string()) } else { fields.optional.push(name.to_string()) }
        }
    }
    // Conditional block: read the flagged values - Purpose: Every one needs a label and a source
    if let Some(value) = top.get("flagged_intensity_values") {
        // Loop block: for each value, read it - Purpose: In file order
        for entry in claim_list(value, "flagged_intensity_values")? {
            // Demand an object - Purpose: Shape check
            let object = claim_object(entry, "flagged_intensity_values entry")?;
            // Refuse other keys - Purpose: Catch mistakes
            claim_keys(object, &["label", "value", "unit", "source"], "flagged_intensity_values entry")?;
            // Read the label - Purpose: Required
            let label = claim_text(object, "label", "flagged_intensity_values")?.ok_or_else(|| error_model_schema("every flagged intensity value needs a label"))?;
            // Read the source - Purpose: No factor without its source
            let source = claim_text(object, "source", "flagged_intensity_values")?.ok_or_else(|| error_model_schema("every flagged intensity value needs a source"))?;
            // Keep the value - Purpose: Base units
            fields.flagged.push(FlaggedValue { label, intensity: claim_converted(object, UnitKind::Intensity, "flagged_intensity_values entry")?, source });
        }
    }
    // Return the fields - Purpose: Ready to use
    Ok(fields)
}
