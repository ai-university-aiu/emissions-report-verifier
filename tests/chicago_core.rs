// Import the local storage - Purpose: Real files, no stand-ins
use emissions_report_verifier::storage_adapter::{LocalStorage, StorageAdapter};
// Import the time reader - Purpose: Test it directly
use emissions_report_verifier::time_stamp::time_stamp_parse;
// Import the unit table - Purpose: Test it directly
use emissions_report_verifier::unit_table::{unit_table_convert, UnitKind};
// Import the comparison - Purpose: Test the tolerance rule directly
use emissions_report_verifier::verification::verification_compare;

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Every unit converts to its base unit
fn test_units_convert_to_base_units() {
    // List kind, value, unit and base value - Purpose: One row per unit
    let rows = [(UnitKind::Energy, 3.6e6, "J", 1.0), (UnitKind::Energy, 3600.0, "kJ", 1.0), (UnitKind::Energy, 3.6, "MJ", 1.0), (UnitKind::Energy, 1000.0, "Wh", 1.0), (UnitKind::Energy, 1.0, "kWh", 1.0), (UnitKind::Energy, 1.0, "MWh", 1e3), (UnitKind::Energy, 1.0, "GWh", 1e6),
        // Emissions rows - Purpose: Base is kilograms
        (UnitKind::Emissions, 1000.0, "gCO2eq", 1.0), (UnitKind::Emissions, 1.0, "kgCO2eq", 1.0), (UnitKind::Emissions, 1.0, "tCO2eq", 1e3),
        // Intensity rows - Purpose: Base is kilograms per kWh
        (UnitKind::Intensity, 500.0, "gCO2eq/kWh", 0.5), (UnitKind::Intensity, 0.5, "kgCO2eq/kWh", 0.5), (UnitKind::Intensity, 0.5, "tCO2eq/MWh", 0.5),
        // Power rows - Purpose: Base is kilowatts
        (UnitKind::Power, 1000.0, "W", 1.0), (UnitKind::Power, 1.0, "kW", 1.0), (UnitKind::Power, 1.0, "MW", 1e3),
        // Duration rows - Purpose: Base is seconds
        (UnitKind::Duration, 1.0, "s", 1.0), (UnitKind::Duration, 1.0, "min", 60.0), (UnitKind::Duration, 1.0, "h", 3600.0), (UnitKind::Duration, 1.0, "d", 86400.0)];
    // Loop block: convert each - Purpose: Compare with the base value
    for (kind, value, unit, base) in rows { assert!((unit_table_convert(kind, value, unit).unwrap() - base).abs() < 1e-9, "{unit}"); }
    // Refuse the wrong kind - Purpose: A power unit is not energy
    assert!(unit_table_convert(UnitKind::Energy, 1.0, "kW").is_err());
    // Refuse a different spelling - Purpose: Units are exact
    assert!(unit_table_convert(UnitKind::Energy, 1.0, "kwh").is_err());
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Both time forms read and impossible dates are refused
fn test_time_stamps() {
    // Check a day apart - Purpose: Seconds between two instants
    assert_eq!(time_stamp_parse("2026-03-01T00:00:00Z").unwrap() - time_stamp_parse("2026-02-28 00:00:00").unwrap(), 86400);
    // Check a leap day - Purpose: 2028 has one
    assert_eq!(time_stamp_parse("2028-03-01 00:00:00").unwrap() - time_stamp_parse("2028-02-28 00:00:00").unwrap(), 172800);
    // Loop block: refused forms - Purpose: No guessing
    for text in ["2026-02-29 00:00:00", "2026-13-01 00:00:00", "2026-01-01 24:00:00", "2026-01-01", "2026-01-01 00:00:00+02:00", "+026-01-01 00:00:00", "2026-01-01 00:00:0é"] { assert!(time_stamp_parse(text).is_none(), "{text}"); }
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The tolerance is inclusive and a computed zero accepts only zero
fn test_tolerance_rule() {
    // Exactly at the edge passes - Purpose: Inclusive
    assert!(verification_compare(101.0, 100.0, 1.0));
    // Just beyond fails - Purpose: Strict beyond
    assert!(!verification_compare(101.1, 100.0, 1.0));
    // Zero matches zero - Purpose: Special case
    assert!(verification_compare(0.0, 0.0, 1.0));
    // Anything else fails against zero - Purpose: No division by zero
    assert!(!verification_compare(0.1, 0.0, 100.0));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The local adapter reads within the limit, writes, and refuses folders
fn test_local_storage() {
    // Choose a private folder - Purpose: No clash between runs
    let folder = std::env::temp_dir().join(format!("emissions_report_verifier_test_{}", std::process::id()));
    // Make it - Purpose: A place for one file
    std::fs::create_dir_all(&folder).unwrap();
    // Name the file - Purpose: Inside the folder
    let file = folder.join("a.json").to_str().unwrap().to_string();
    // Write it - Purpose: Through the adapter
    LocalStorage.storage_adapter_write_bytes(&file, b"12345").unwrap();
    // Read it - Purpose: The same bytes
    assert_eq!(LocalStorage.storage_adapter_read_bytes(&file, 5).unwrap(), b"12345");
    // Refuse a tighter limit - Purpose: Exit code three
    assert_eq!(LocalStorage.storage_adapter_read_bytes(&file, 4).unwrap_err().exit_code, 3);
    // Refuse a folder - Purpose: Not a file
    assert_eq!(LocalStorage.storage_adapter_read_bytes(folder.to_str().unwrap(), 5).unwrap_err().exit_code, 3);
    // Refuse a cloud address in the local adapter - Purpose: Never treat it as a path
    assert_eq!(LocalStorage.storage_adapter_read_bytes("s3://bucket/a.json", 5).unwrap_err().exit_code, 3);
    // Clean up - Purpose: Leave nothing behind
    std::fs::remove_dir_all(&folder).unwrap();
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Another spelling of the claim path still cannot be overwritten
fn test_report_file_under_another_spelling_is_refused() {
    // Choose a private folder - Purpose: No clash between runs
    let folder = std::env::temp_dir().join(format!("emissions_report_verifier_same_{}", std::process::id()));
    // Make it - Purpose: A place for one file
    std::fs::create_dir_all(&folder).unwrap();
    // Write the claim - Purpose: Something to protect
    std::fs::write(folder.join("claim.json"), "{}").unwrap();
    // Name it twice - Purpose: The same file spelled two ways
    let (claim, report) = (format!("{}/claim.json", folder.display()), format!("{}/./claim.json", folder.display()));
    // Build the arguments - Purpose: The report points at the claim
    let argv: Vec<String> = ["emissions_report_verifier", "check", "--claim", &claim, "--report_file", &report].iter().map(|text| text.to_string()).collect();
    // Run the command - Purpose: Expect refusal
    let code = emissions_report_verifier::command_line::command_line_execute(&argv, &LocalStorage, &mut Vec::new(), &mut Vec::new());
    // Check the code and the file - Purpose: Refused and untouched
    assert_eq!((code, std::fs::read_to_string(folder.join("claim.json")).unwrap().as_str()), (2, "{}"));
    // Clean up - Purpose: Leave nothing behind
    std::fs::remove_dir_all(&folder).unwrap();
}
