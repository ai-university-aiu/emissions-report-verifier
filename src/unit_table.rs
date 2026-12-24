// Import the error helpers - Purpose: A wrong unit is a schema error
use crate::error_model::{error_model_schema, Outcome};

// Apply the attribute below to the next item - Purpose: Kinds are small values
#[derive(Clone, Copy, Debug)]
// Define the type called UnitKind - Purpose: A unit only fits its own kind of quantity
pub enum UnitKind { Energy, Emissions, Intensity, Power, Duration }

// Define the largest accepted value - Purpose: Products of accepted values stay finite
pub const MAXIMUM_VALUE: f64 = 1e18;

// Define a function called unit_table_check_value with a value and a name - Purpose: Only finite non-negative bounded numbers are quantities
pub fn unit_table_check_value(value: f64, name: &str) -> Outcome<f64> {
    // Conditional block: out of range - Purpose: Refuse it
    if !(0.0..=MAXIMUM_VALUE).contains(&value) { return Err(error_model_schema(&format!("{name} must be a number from 0 to 1e18"))); }
    // Return the value - Purpose: Accepted
    Ok(value)
}

// Define a function called unit_table_convert with a kind, a value and a unit - Purpose: Convert to kWh, kilograms, kilograms per kWh, kW or seconds
pub fn unit_table_convert(kind: UnitKind, value: f64, unit: &str) -> Outcome<f64> {
    // Conditional block: find the multiplier and divisor - Purpose: Division keeps round numbers exact
    let (multiplier, divisor) = match (kind, unit) {
        // Arms for energy - Purpose: Base is kilowatt-hours
        (UnitKind::Energy, "J") => (1.0, 3.6e6), (UnitKind::Energy, "kJ") => (1.0, 3600.0), (UnitKind::Energy, "MJ") => (1.0, 3.6), (UnitKind::Energy, "Wh") => (1.0, 1000.0), (UnitKind::Energy, "kWh") => (1.0, 1.0), (UnitKind::Energy, "MWh") => (1e3, 1.0), (UnitKind::Energy, "GWh") => (1e6, 1.0),
        // Arms for emissions - Purpose: Base is kilograms of CO2eq
        (UnitKind::Emissions, "gCO2eq") => (1.0, 1000.0), (UnitKind::Emissions, "kgCO2eq") => (1.0, 1.0), (UnitKind::Emissions, "tCO2eq") => (1e3, 1.0),
        // Arms for intensity - Purpose: Base is kilograms per kilowatt-hour
        (UnitKind::Intensity, "gCO2eq/kWh") => (1.0, 1000.0), (UnitKind::Intensity, "kgCO2eq/kWh") | (UnitKind::Intensity, "tCO2eq/MWh") => (1.0, 1.0),
        // Arms for power - Purpose: Base is kilowatts
        (UnitKind::Power, "W") => (1.0, 1000.0), (UnitKind::Power, "kW") => (1.0, 1.0), (UnitKind::Power, "MW") => (1e3, 1.0),
        // Arms for duration - Purpose: Base is seconds
        (UnitKind::Duration, "s") => (1.0, 1.0), (UnitKind::Duration, "min") => (60.0, 1.0), (UnitKind::Duration, "h") => (3600.0, 1.0), (UnitKind::Duration, "d") => (86400.0, 1.0),
        // Arm for everything else - Purpose: Unit confusion is refused
        _ => return Err(error_model_schema(&format!("the unit \"{}\" is not accepted for {kind:?}", unit.escape_default()))),
    };
    // Convert - Purpose: Check the value first
    Ok(unit_table_check_value(value, unit)? * multiplier / divisor)
}
