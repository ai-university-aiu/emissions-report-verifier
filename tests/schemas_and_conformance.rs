// Declare the shared helpers - Purpose: Reuse the command runner
mod common;
// Import the helpers - Purpose: Replay cases through the real command line code
use common::run_program;
// Import the local storage - Purpose: Cases read committed files
use emissions_report_verifier::storage_adapter::LocalStorage;
// Import the JSON value - Purpose: Read schemas and documents
use serde_json::Value;

// Define a function called read_json with a path - Purpose: Read one committed JSON file
fn read_json(path: &str) -> Value {
    // Read and parse - Purpose: A broken file fails the test
    serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|_| panic!("cannot read {path}"))).unwrap_or_else(|_| panic!("bad JSON in {path}"))
}

// Define a function called validator with a schema name - Purpose: Load one published schema
fn validator(name: &str) -> jsonschema::Validator {
    // Build the validator - Purpose: The schema itself must be valid
    jsonschema::validator_for(&read_json(&format!("schemas/{name}.schema.json"))).unwrap()
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Schemas accept every example file and every recorded report
fn test_schemas_accept_examples_and_recorded_reports() {
    // Load the three schemas - Purpose: Claim, fields and report
    let (claim, fields, report) = (validator("claim_file"), validator("required_fields"), validator("consistency_report"));
    // Loop block: for each example, pick its schema by name - Purpose: All committed examples
    for entry in std::fs::read_dir("examples").unwrap() {
        // Take the path - Purpose: As text
        let path = entry.unwrap().path().to_str().unwrap().to_string();
        // Conditional block: JSON examples only - Purpose: Tracker files have no schema
        if path.ends_with(".json") { let chosen = if path.contains("fields") { &fields } else { &claim }; assert!(chosen.is_valid(&read_json(&path)), "{path}"); }
    }
    // Create a counter - Purpose: At least some reports are checked
    let mut counted = 0;
    // Loop block: for each recorded JSON report, check it - Purpose: Output matches its schema
    for case in std::fs::read_dir("conformance/cases").unwrap() {
        // Read the recorded output - Purpose: Text reports are skipped
        let text = std::fs::read_to_string(case.unwrap().path().join("expected_output.txt")).unwrap();
        // Conditional block: a check report - Purpose: It holds a checks list
        if let Ok(document) = serde_json::from_str::<Value>(&text) && document.get("checks").is_some() { assert!(report.is_valid(&document), "{text}"); counted += 1; }
    }
    // Check the count - Purpose: An empty check proves nothing
    assert!(counted >= 8);
    // Refuse a wrong unit - Purpose: The schema is strict too
    assert!(!claim.is_valid(&serde_json::json!({"claim": {"emissions": {"value": 1, "unit": "kg"}}})));
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Every conformance case reproduces its output byte for byte and its exit code
fn test_conformance_suite_replays_byte_for_byte() {
    // List the case folders in sorted order - Purpose: Deterministic replay
    let mut cases: Vec<std::path::PathBuf> = std::fs::read_dir("conformance/cases").unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Check there are cases - Purpose: An empty suite proves nothing
    assert!(cases.len() >= 12);
    // Loop block: for each case, replay it - Purpose: The whole suite
    for case in &cases {
        // Read the arguments, one per line - Purpose: The recorded command line
        let text = std::fs::read_to_string(case.join("arguments.txt")).unwrap();
        // Split them - Purpose: One argument each
        let arguments: Vec<&str> = text.lines().collect();
        // Read the expected output and code - Purpose: The recorded answer
        let expected = std::fs::read_to_string(case.join("expected_output.txt")).unwrap();
        // Read the expected exit code - Purpose: The recorded status
        let expected_code: i32 = std::fs::read_to_string(case.join("expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Run the case - Purpose: Capture code and output
        let (code, output, _) = run_program(&LocalStorage, &arguments);
        // Compare both - Purpose: Byte-exact
        assert_eq!((code, output), (expected_code, expected), "{}", case.display());
    }
}
