// Declare the shared helpers - Purpose: Reuse the stand-in disk
mod common;
// Import the helpers - Purpose: Run commands
use common::{run_program, stand_in_with};
// Import the property testing tools - Purpose: Many generated cases
use proptest::prelude::*;

// Define a function called code_for with energy, intensity, emissions and the energy unit factor - Purpose: Run check on a generated claim
fn code_for(energy: f64, unit: &str, intensity: f64, emissions: f64) -> i32 {
    // Build the claim - Purpose: All provenance present
    let claim = serde_json::json!({"claim": {"total_energy": {"value": energy, "unit": unit}, "emissions": {"value": emissions, "unit": "kgCO2eq"},
        // Intensity, method and hardware - Purpose: Provenance
        "carbon_intensity": {"value": intensity, "unit": "kgCO2eq/kWh", "source": "s"}, "method": "m", "hardware": "h",
        // The window - Purpose: One day
        "time_window": {"start": "2026-01-01 00:00:00", "end": "2026-01-02 00:00:00"}}});
    // Run the command - Purpose: Default tolerance
    run_program(&stand_in_with(&[("c", &claim.to_string())]), &["check", "--claim", "c"]).0
}

// Declare the properties - Purpose: Rules that hold for every input
proptest! {
    // Mark as a test - Purpose: Run under the harness
    #[test]
    // Define the property - Purpose: A correctly multiplied claim always passes
    fn test_consistent_claims_always_pass(energy in 0.001f64..1e9, intensity in 0.001f64..2.0) {
        // Expect success - Purpose: Exact product
        prop_assert_eq!(code_for(energy, "kWh", intensity, energy * intensity), 0);
    }

    // Mark as a test - Purpose: Run under the harness
    #[test]
    // Define the property - Purpose: A change larger than the tolerance is always found
    fn test_large_changes_are_always_found(energy in 0.001f64..1e9, intensity in 0.001f64..2.0, factor in 1.02f64..100.0) {
        // Expect a finding above - Purpose: Too high
        prop_assert_eq!(code_for(energy, "kWh", intensity, energy * intensity * factor), 1);
        // Expect a finding below - Purpose: Too low
        prop_assert_eq!(code_for(energy, "kWh", intensity, energy * intensity / factor), 1);
    }

    // Mark as a test - Purpose: Run under the harness
    #[test]
    // Define the property - Purpose: The unit chosen for energy does not change the verdict
    fn test_unit_choice_does_not_change_the_verdict(energy in 0.001f64..1e6, intensity in 0.001f64..2.0, factor in 0.5f64..1.5) {
        // Compare the two spellings - Purpose: Same quantity
        let plain = code_for(energy, "kWh", intensity, energy * intensity * factor);
        // Skip cases on the tolerance edge - Purpose: Rounding could differ there
        prop_assume!((( factor - 1.0).abs() - 0.01).abs() > 0.0005);
        // Compare - Purpose: Same answer
        prop_assert_eq!(code_for(energy * 1000.0, "Wh", intensity, energy * intensity * factor), plain);
    }

    // Mark as a test - Purpose: Run under the harness
    #[test]
    // Define the property - Purpose: Arbitrary bytes never crash any reader
    fn test_arbitrary_bytes_never_crash(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        // Build a disk - Purpose: The same junk in every role
        let storage = stand_in_with(&[("c", "{}")]);
        // Store the junk - Purpose: As raw bytes
        storage.files.borrow_mut().insert("j".into(), bytes);
        // Loop block: each reader - Purpose: Only documented codes
        for arguments in [vec!["check", "--claim", "j"], vec!["validate", "--required_fields", "j"], vec!["check", "--claim", "c", "--tracker_csv", "j"]] { prop_assert!(run_program(&storage, &arguments).0 <= 3); }
    }

    // Mark as a test - Purpose: Run under the harness
    #[test]
    // Define the property - Purpose: Arbitrary text inside JSON strings and numbers never crashes
    fn test_arbitrary_claim_values_never_crash(text in ".{0,40}", number in any::<f64>()) {
        // Build a claim of odd values - Purpose: Times, units and names
        let claim = serde_json::json!({"claim": {"method": text, "emissions": {"value": number, "unit": text}, "time_window": {"start": text, "end": text}}});
        // Only documented codes - Purpose: No crash
        prop_assert!(run_program(&stand_in_with(&[("c", &claim.to_string())]), &["check", "--claim", "c"]).0 <= 3);
    }
}
