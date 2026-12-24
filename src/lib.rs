// Describe the crate - Purpose: The library holds the whole tool; the program file only wires it to the process

// Declare the claim module - Purpose: Read and validate the claim file
pub mod claim;
// Declare the command line module - Purpose: Parse arguments and choose the exit code
pub mod command_line;
// Declare the error module - Purpose: Error kinds and their exit codes
pub mod error_model;
// Declare the fallback module - Purpose: Match intensities against the user's flagged values
pub mod fallback_detector;
// Declare the report writer module - Purpose: Render the report
pub mod report_writer;
// Declare the required fields module - Purpose: Read the fields file and hold the default lists
pub mod required_fields;
// Declare the storage module - Purpose: The one door to stored bytes
pub mod storage_adapter;
// Declare the strict JSON module - Purpose: Refuse repeated keys
pub mod strict_json_checking;
// Declare the time module - Purpose: Read times and count seconds
pub mod time_stamp;
// Declare the tracker module - Purpose: Read tracker rows
pub mod tracker_table;
// Declare the unit module - Purpose: Convert units to base units
pub mod unit_table;
// Declare the verification module - Purpose: Run the checks
pub mod verification;

// Apply the attribute below to the next item - Purpose: Build the cloud adapter only when asked
#[cfg(feature = "cloud_storage")]
// Declare the cloud module - Purpose: Serve the three cloud address forms
pub mod cloud_storage;
