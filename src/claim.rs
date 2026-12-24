// Import the error helpers - Purpose: Shape errors are schema errors
use crate::error_model::{error_model_schema, Outcome};
// Import the time reader - Purpose: Read windows and measure times
use crate::time_stamp::time_stamp_parse;
// Import the unit table - Purpose: Convert every quantity on the way in
use crate::unit_table::{unit_table_check_value, unit_table_convert, UnitKind};
// Import the JSON value types - Purpose: The parsed document
use serde_json::{Map, Value};

// Define the top-level keys - Purpose: The BoAmps sections and the claim block
const TOP_LEVEL_KEYS: [&str; 9] = ["header", "task", "measures", "system", "software", "infrastructure", "environment", "quality", "claim"];
// Define the claim block keys - Purpose: A typing mistake must not pass silently
const CLAIM_KEYS: [&str; 11] = ["total_energy", "emissions", "carbon_intensity", "method", "hardware", "component_energies", "average_power", "duration", "power_usage_effectiveness", "time_window", "source_document"];

// Define the structure called Measure - Purpose: The BoAmps measure fields this tool reads
#[derive(Default, Debug)]
// Define the fields - Purpose: Energy in kWh and time in seconds, as BoAmps fixes them
pub struct Measure { pub method: Option<String>, pub power_consumption: Option<f64>, pub duration: Option<f64>, pub date_time: Option<i64> }

// Define the structure called Claim - Purpose: Everything read from a claim file, already in base units
#[derive(Default, Debug)]
// Define the fields - Purpose: Absent means not stated
pub struct Claim {
    // Field of total energy in kWh - Purpose: From the claim block
    pub total_energy: Option<f64>,
    // Field of emissions in kilograms - Purpose: From the claim block
    pub emissions: Option<f64>,
    // Field of intensity in kilograms per kWh - Purpose: From the claim block
    pub carbon_intensity: Option<f64>,
    // Field of the intensity source - Purpose: Provenance
    pub intensity_source: Option<String>,
    // Field of the method - Purpose: Provenance
    pub method: Option<String>,
    // Field of the hardware - Purpose: Provenance
    pub hardware: Option<String>,
    // Field of component energies in kWh - Purpose: Parts of the total
    pub component_energies: Option<Vec<f64>>,
    // Field of average power in kW - Purpose: For power times time
    pub average_power: Option<f64>,
    // Field of duration in seconds - Purpose: For power times time
    pub duration: Option<f64>,
    // Field of power usage effectiveness and whether the total includes it - Purpose: Data center overhead
    pub power_usage_effectiveness: Option<(f64, bool)>,
    // Field of the time window - Purpose: Start and end in seconds
    pub time_window: Option<(i64, i64)>,
    // Field of measures - Purpose: BoAmps entries
    pub measures: Vec<Measure>,
    // Field saying hardware components are listed - Purpose: Provenance
    pub has_components: bool,
    // Field saying a location is stated - Purpose: Optional provenance
    pub has_location: bool,
    // Field of the environment intensity in kilograms per kWh - Purpose: The BoAmps intensity
    pub environment_intensity: Option<f64>,
}

// Define a function called claim_object with a value and a name - Purpose: Demand an object
pub fn claim_object<'a>(value: &'a Value, name: &str) -> Outcome<&'a Map<String, Value>> {
    // Return the object or refuse - Purpose: Shape check
    value.as_object().ok_or_else(|| error_model_schema(&format!("{name} must be an object")))
}

// Define a function called claim_list with a value and a name - Purpose: Demand a list
pub fn claim_list<'a>(value: &'a Value, name: &str) -> Outcome<&'a Vec<Value>> {
    // Return the list or refuse - Purpose: Shape check
    value.as_array().ok_or_else(|| error_model_schema(&format!("{name} must be a list")))
}

// Define a function called claim_keys with an object, the allowed keys and a name - Purpose: Refuse unknown keys
pub fn claim_keys(object: &Map<String, Value>, allowed: &[&str], name: &str) -> Outcome<()> {
    // Conditional block: find the first unknown key - Purpose: Name it
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) { return Err(error_model_schema(&format!("{name} has the unknown key \"{}\"", key.escape_default()))); }
    // Accept - Purpose: All keys are known
    Ok(())
}

// Define a function called claim_text with an object, a key and a name - Purpose: Read optional text, where blank counts as absent
pub fn claim_text(object: &Map<String, Value>, key: &str, name: &str) -> Outcome<Option<String>> {
    // Conditional block: choose by what is there - Purpose: Only text is accepted
    match object.get(key) {
        // Arm for absent - Purpose: Not stated
        None => Ok(None),
        // Arm for text - Purpose: Trim it
        Some(Value::String(text)) => Ok(Some(text.trim().to_string()).filter(|text| !text.is_empty())),
        // Arm for other kinds - Purpose: Refuse
        Some(_) => Err(error_model_schema(&format!("{name}.{key} must be text"))),
    }
}

// Define a function called claim_number with an object, a key and a name - Purpose: Read an optional bounded number
fn claim_number(object: &Map<String, Value>, key: &str, name: &str) -> Outcome<Option<f64>> {
    // Conditional block: absent - Purpose: Not stated
    let Some(value) = object.get(key) else { return Ok(None) };
    // Demand a number - Purpose: Text is refused
    let number = value.as_f64().ok_or_else(|| error_model_schema(&format!("{name}.{key} must be a number")))?;
    // Check the range - Purpose: Finite and not negative
    unit_table_check_value(number, &format!("{name}.{key}")).map(Some)
}

// Define a function called claim_converted with an object, a kind and a name - Purpose: Read value and unit and convert
pub fn claim_converted(object: &Map<String, Value>, kind: UnitKind, name: &str) -> Outcome<f64> {
    // Read the value - Purpose: Required in a quantity
    let value = claim_number(object, "value", name)?.ok_or_else(|| error_model_schema(&format!("{name} needs a value")))?;
    // Read the unit - Purpose: Required in a quantity
    let unit = claim_text(object, "unit", name)?.ok_or_else(|| error_model_schema(&format!("{name} needs a unit")))?;
    // Convert - Purpose: Base units
    unit_table_convert(kind, value, &unit)
}

// Define a function called claim_quantity with the claim block, a key and a kind - Purpose: Read one optional quantity
fn claim_quantity(block: &Map<String, Value>, key: &str, kind: UnitKind) -> Outcome<Option<f64>> {
    // Conditional block: absent - Purpose: Not stated
    let Some(value) = block.get(key) else { return Ok(None) };
    // Demand an object with only value and unit - Purpose: Shape check
    let object = claim_object(value, key)?;
    // Refuse other keys - Purpose: Catch mistakes
    claim_keys(object, &["value", "unit"], key)?;
    // Convert - Purpose: Base units
    claim_converted(object, kind, key).map(Some)
}

// Define a function called claim_time with an object, a key and a name - Purpose: Read an optional time
fn claim_time(object: &Map<String, Value>, key: &str, name: &str) -> Outcome<Option<i64>> {
    // Conditional block: absent - Purpose: Not stated
    let Some(text) = claim_text(object, key, name)? else { return Ok(None) };
    // Read the time - Purpose: Refuse other forms
    time_stamp_parse(&text).map(Some).ok_or_else(|| error_model_schema(&format!("{name}.{key} must be written YYYY-MM-DD HH:MM:SS")))
}

// Define a function called claim_parse with a document - Purpose: Turn a parsed claim file into a Claim
pub fn claim_parse(document: &Value) -> Outcome<Claim> {
    // Demand an object - Purpose: The file is one object
    let top = claim_object(document, "the claim file")?;
    // Refuse unknown sections - Purpose: Catch mistakes
    claim_keys(top, &TOP_LEVEL_KEYS, "the claim file")?;
    // Start empty - Purpose: Fill what is stated
    let mut claim = Claim::default();
    // Conditional block: read the claim block - Purpose: The stated results
    if let Some(value) = top.get("claim") { claim_parse_block(claim_object(value, "claim")?, &mut claim)?; }
    // Conditional block: read the measures - Purpose: BoAmps entries
    if let Some(value) = top.get("measures") {
        // Loop block: for each entry, read its fields - Purpose: Other BoAmps fields are ignored
        for entry in claim_list(value, "measures")? {
            // Demand an object - Purpose: Shape check
            let object = claim_object(entry, "measures entry")?;
            // Keep the fields - Purpose: Fixed BoAmps units
            claim.measures.push(Measure { method: claim_text(object, "measurementMethod", "measures")?, power_consumption: claim_number(object, "powerConsumption", "measures")?, duration: claim_number(object, "measurementDuration", "measures")?, date_time: claim_time(object, "measurementDateTime", "measures")? });
        }
    }
    // Conditional block: read the infrastructure - Purpose: Hardware provenance
    if let Some(value) = top.get("infrastructure") {
        // Conditional block: read the components - Purpose: A non-empty list of objects counts
        if let Some(components) = claim_object(value, "infrastructure")?.get("components") {
            // Read the list - Purpose: Shape check
            let list = claim_list(components, "infrastructure.components")?;
            // Note the hardware - Purpose: Empty objects do not count
            claim.has_components = list.iter().any(|entry| entry.as_object().is_some_and(|object| !object.is_empty()));
        }
    }
    // Conditional block: read the environment - Purpose: Location and intensity
    if let Some(value) = top.get("environment") {
        // Demand an object - Purpose: Shape check
        let object = claim_object(value, "environment")?;
        // Note a location - Purpose: Either field counts
        claim.has_location = claim_text(object, "country", "environment")?.is_some() || claim_text(object, "location", "environment")?.is_some();
        // Read the intensity - Purpose: BoAmps fixes grams per kWh
        claim.environment_intensity = claim_number(object, "powerSourceCarbonIntensity", "environment")?.map(|grams| grams / 1000.0);
    }
    // Return the claim - Purpose: Ready to verify
    Ok(claim)
}

// Define a function called claim_parse_block with the claim block and a claim - Purpose: Read the stated results
fn claim_parse_block(block: &Map<String, Value>, claim: &mut Claim) -> Outcome<()> {
    // Refuse unknown keys - Purpose: Catch mistakes
    claim_keys(block, &CLAIM_KEYS, "claim")?;
    // Read the plain quantities - Purpose: Value with unit
    claim.total_energy = claim_quantity(block, "total_energy", UnitKind::Energy)?;
    // Read emissions - Purpose: Value with unit
    claim.emissions = claim_quantity(block, "emissions", UnitKind::Emissions)?;
    // Read average power - Purpose: Value with unit
    claim.average_power = claim_quantity(block, "average_power", UnitKind::Power)?;
    // Read duration - Purpose: Value with unit
    claim.duration = claim_quantity(block, "duration", UnitKind::Duration)?;
    // Read the two texts - Purpose: Provenance
    claim.method = claim_text(block, "method", "claim")?;
    // Read hardware - Purpose: Provenance
    claim.hardware = claim_text(block, "hardware", "claim")?;
    // Check the note about where the claim was published - Purpose: Free text that no check reads
    claim_text(block, "source_document", "claim")?;
    // Conditional block: read the intensity - Purpose: Value and unit go together, source may stand alone
    if let Some(value) = block.get("carbon_intensity") {
        // Demand an object - Purpose: Shape check
        let object = claim_object(value, "carbon_intensity")?;
        // Refuse other keys - Purpose: Catch mistakes
        claim_keys(object, &["value", "unit", "source"], "carbon_intensity")?;
        // Read the source - Purpose: Provenance
        claim.intensity_source = claim_text(object, "source", "carbon_intensity")?;
        // Conditional block: a number or a unit is present - Purpose: Then both are needed
        if object.contains_key("value") || object.contains_key("unit") { claim.carbon_intensity = Some(claim_converted(object, UnitKind::Intensity, "carbon_intensity")?); }
    }
    // Conditional block: read the component energies - Purpose: Named parts
    if let Some(value) = block.get("component_energies") {
        // Create the list - Purpose: Collect values
        let mut parts = Vec::new();
        // Loop block: for each part, convert it - Purpose: All in kWh
        for entry in claim_list(value, "component_energies")? {
            // Demand an object - Purpose: Shape check
            let object = claim_object(entry, "component_energies entry")?;
            // Refuse other keys - Purpose: Catch mistakes
            claim_keys(object, &["name", "value", "unit"], "component_energies entry")?;
            // Demand a name - Purpose: A part must be identified
            claim_text(object, "name", "component_energies")?.ok_or_else(|| error_model_schema("every component energy needs a name"))?;
            // Keep the value - Purpose: Base units
            parts.push(claim_converted(object, UnitKind::Energy, "component_energies entry")?);
        }
        // Conditional block: keep a non-empty list - Purpose: An empty list states nothing
        if !parts.is_empty() { claim.component_energies = Some(parts); }
    }
    // Conditional block: read the data center overhead - Purpose: Value and placement
    if let Some(value) = block.get("power_usage_effectiveness") {
        // Demand an object - Purpose: Shape check
        let object = claim_object(value, "power_usage_effectiveness")?;
        // Refuse other keys - Purpose: Catch mistakes
        claim_keys(object, &["value", "included_in_total_energy"], "power_usage_effectiveness")?;
        // Read the factor - Purpose: It cannot be below one
        let factor = claim_number(object, "value", "power_usage_effectiveness")?.filter(|factor| *factor >= 1.0).ok_or_else(|| error_model_schema("power_usage_effectiveness.value must be a number of at least 1"))?;
        // Read the placement - Purpose: Required to know where it goes
        let included = object.get("included_in_total_energy").and_then(Value::as_bool).ok_or_else(|| error_model_schema("power_usage_effectiveness.included_in_total_energy must be true or false"))?;
        // Keep both - Purpose: Used by two checks
        claim.power_usage_effectiveness = Some((factor, included));
    }
    // Conditional block: read the time window - Purpose: Both ends
    if let Some(value) = block.get("time_window") {
        // Demand an object - Purpose: Shape check
        let object = claim_object(value, "time_window")?;
        // Refuse other keys - Purpose: Catch mistakes
        claim_keys(object, &["start", "end"], "time_window")?;
        // Read the start - Purpose: Required when a window is given
        let start = claim_time(object, "start", "time_window")?.ok_or_else(|| error_model_schema("time_window needs a start"))?;
        // Read the end - Purpose: Required when a window is given
        let end = claim_time(object, "end", "time_window")?.ok_or_else(|| error_model_schema("time_window needs an end"))?;
        // Keep both - Purpose: Used by the window check
        claim.time_window = Some((start, end));
    }
    // Finish - Purpose: The block is read
    Ok(())
}
