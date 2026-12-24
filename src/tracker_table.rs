// Import the error helpers - Purpose: Broken text is unreadable, broken meaning is a schema error
use crate::error_model::{error_model_schema, error_model_unreadable, Outcome};
// Import the value check - Purpose: Finite and not negative
use crate::unit_table::unit_table_check_value;
// Import the set - Purpose: Find repeated names
use std::collections::BTreeSet;

// Define the largest row count - Purpose: Bound the work
pub const MAXIMUM_ROWS: usize = 100_000;

// Define the structure called TrackerRow - Purpose: One tracker run
#[derive(Debug)]
// Define the fields - Purpose: kWh and kilograms, and the three parts when all are present
pub struct TrackerRow { pub energy: f64, pub emissions: f64, pub components: Option<f64> }

// Define a function called tracker_table_parse with bytes - Purpose: Read tracker rows in the CodeCarbon column names
pub fn tracker_table_parse(bytes: &[u8]) -> Outcome<Vec<TrackerRow>> {
    // Create the reader - Purpose: Rows of unequal length are refused by default
    let mut reader = csv::Reader::from_reader(bytes);
    // Read the header row - Purpose: Find columns by name
    let headers = reader.headers().map_err(|error| error_model_unreadable(&format!("the tracker file is not valid CSV: {error}")))?.clone();
    // Create the set of names - Purpose: Find repeats
    let mut seen = BTreeSet::new();
    // Conditional block: a repeated name - Purpose: It would be ambiguous
    if let Some(name) = headers.iter().find(|name| !seen.insert(name.to_string())) { return Err(error_model_schema(&format!("the tracker file repeats the column \"{}\"", name.escape_default()))); }
    // Define finding a column - Purpose: By exact name
    let column = |name: &str| headers.iter().position(|header| header == name);
    // Demand the two needed columns - Purpose: Nothing can be checked without them
    let (Some(energy), Some(emissions)) = (column("energy_consumed"), column("emissions")) else { return Err(error_model_schema("the tracker file needs the columns energy_consumed and emissions")) };
    // Find the optional columns - Purpose: Parts and run names
    let (parts, run) = ([column("cpu_energy"), column("gpu_energy"), column("ram_energy")], column("run_id"));
    // Create the results - Purpose: And the run names already seen
    let (mut rows, mut runs) = (Vec::new(), BTreeSet::new());
    // Loop block: for each record, read its numbers - Purpose: Every row counts
    for record in reader.records() {
        // Read the record - Purpose: Bad CSV is unreadable
        let record = record.map_err(|error| error_model_unreadable(&format!("the tracker file is not valid CSV: {error}")))?;
        // Conditional block: too many rows - Purpose: Bound the work
        if rows.len() >= MAXIMUM_ROWS { return Err(error_model_unreadable("the tracker file has more than 100000 rows")); }
        // Define reading one number - Purpose: Same rules everywhere
        let number = |index: usize| -> Outcome<f64> {
            // Parse the cell - Purpose: Text is refused
            let value: f64 = record.get(index).unwrap_or("").trim().parse().map_err(|_| error_model_schema(&format!("tracker row {} holds a cell that is not a number", rows.len() + 1)))?;
            // Check the range - Purpose: Finite and not negative
            unit_table_check_value(value, "a tracker value")
        };
        // Conditional block: a repeated run - Purpose: It would be counted twice
        if let Some(name) = run.and_then(|index| record.get(index)).filter(|name| !name.is_empty()) && !runs.insert(name.to_string()) { return Err(error_model_schema(&format!("the tracker file repeats the run_id \"{}\"", name.escape_default()))); }
        // Sum the parts when all three columns exist - Purpose: A partial set cannot be compared
        let components = match parts { [Some(cpu), Some(gpu), Some(ram)] => Some(number(cpu)? + number(gpu)? + number(ram)?), _ => None };
        // Keep the row - Purpose: In file order
        rows.push(TrackerRow { energy: number(energy)?, emissions: number(emissions)?, components });
    }
    // Conditional block: no rows - Purpose: An empty table proves nothing
    if rows.is_empty() { return Err(error_model_schema("the tracker file has no data row")); }
    // Return the rows - Purpose: Ready to verify
    Ok(rows)
}
