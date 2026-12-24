// Import the claim reader - Purpose: The main input
use crate::claim::claim_parse;
// Import the error helpers - Purpose: Bad options are configuration errors
use crate::error_model::{error_model_schema, Outcome};
// Import the report writers - Purpose: Two forms
use crate::report_writer::{report_writer_json, report_writer_text};
// Import the fields reader - Purpose: The optional second input
use crate::required_fields::{required_fields_parse, RequiredFields};
// Import the storage trait - Purpose: All bytes pass through it
use crate::storage_adapter::StorageAdapter;
// Import the strict reader - Purpose: No repeated keys
use crate::strict_json_checking::strict_json_checking_read;
// Import the tracker reader - Purpose: The optional third input
use crate::tracker_table::tracker_table_parse;
// Import the checks - Purpose: The work
use crate::verification::verification_verify;
// Import the argument parser - Purpose: Declare the command line once
use clap::{Parser, Subcommand, ValueEnum};

// Define the size limit of JSON inputs - Purpose: One mebibyte
pub const MAXIMUM_JSON_BYTES: u64 = 1024 * 1024;
// Define the size limit of the tracker file - Purpose: Sixteen mebibytes
pub const MAXIMUM_TRACKER_BYTES: u64 = 16 * 1024 * 1024;

// Declare the parser - Purpose: The program description and version
#[derive(Parser)]
// Name the program - Purpose: Shown in help
#[command(name = "emissions_report_verifier", version, about = "Recomputes the arithmetic of a stated energy and carbon claim and lists missing provenance. It does not measure power.")]
// Define the arguments - Purpose: One subcommand
struct Arguments {
    // Field of the subcommand - Purpose: check or validate
    #[command(subcommand)]
    // Hold the command - Purpose: Chosen by the user
    command: Command,
}

// Declare the subcommands - Purpose: The documented contract
#[derive(Subcommand)]
// Define the two commands - Purpose: check and validate
enum Command {
    /// Check one claim file
    // Define check - Purpose: The main command
    Check {
        // Name the option - Purpose: The claim location
        #[arg(long)]
        // Hold it - Purpose: Required
        claim: String,
        // Name the option with its exact spelling - Purpose: Whole words with underscores
        #[arg(long = "tolerance_percent", default_value_t = 1.0, allow_negative_numbers = true)]
        // Hold it - Purpose: Percentage
        tolerance_percent: f64,
        // Name the option - Purpose: The fields file
        #[arg(long = "required_fields")]
        // Hold it - Purpose: Optional
        required_fields: Option<String>,
        // Name the option - Purpose: The tracker file
        #[arg(long = "tracker_csv")]
        // Hold it - Purpose: Optional
        tracker_csv: Option<String>,
        // Name the option - Purpose: Where to write the report
        #[arg(long = "report_file")]
        // Hold it - Purpose: Optional
        report_file: Option<String>,
        // Name the option - Purpose: json or text
        #[arg(long = "output_format", value_enum, default_value = "json")]
        // Hold it - Purpose: Chosen form
        output_format: OutputFormat,
    },
    /// Validate a required fields file
    // Define validate - Purpose: Check the fields file alone
    Validate {
        // Name the option - Purpose: The fields file
        #[arg(long = "required_fields")]
        // Hold it - Purpose: Required
        required_fields: String,
    },
}

// Declare the output forms - Purpose: Two choices
#[derive(Clone, Copy, ValueEnum)]
// Define the forms - Purpose: Machine or human
enum OutputFormat { Json, Text }

// Define a function called command_line_read_fields with storage and a location - Purpose: Read and validate a fields file
fn command_line_read_fields(storage: &dyn StorageAdapter, location: &str) -> Outcome<RequiredFields> {
    // Read the bytes - Purpose: Within the limit
    let bytes = storage.storage_adapter_read_bytes(location, MAXIMUM_JSON_BYTES)?;
    // Parse and validate - Purpose: Strict
    required_fields_parse(&strict_json_checking_read(&bytes, location)?)
}

// Define a function called command_line_same_location with two locations - Purpose: Notice the same local file under another spelling
fn command_line_same_location(first: &str, second: &str) -> bool {
    // Compare the text, then the resolved paths when both exist - Purpose: Cloud addresses never resolve and compare as text
    first == second || matches!((std::fs::canonicalize(first), std::fs::canonicalize(second)), (Ok(one), Ok(other)) if one == other)
}

// Define a function called command_line_run with the command, storage and output - Purpose: Do the work and return zero or one
fn command_line_run(command: Command, storage: &dyn StorageAdapter, output: &mut dyn std::io::Write) -> Outcome<i32> {
    // Conditional block: choose by command - Purpose: Two commands
    match command {
        // Arm for validate - Purpose: Read the file and confirm
        Command::Validate { required_fields } => {
            // Read it - Purpose: Errors leave here
            let fields = command_line_read_fields(storage, &required_fields)?;
            // Build the answer - Purpose: Small and fixed
            let answer = serde_json::json!({"status": "valid", "required_fields": fields.required, "optional_fields": fields.optional, "flagged_intensity_value_count": fields.flagged.len()});
            // Print it - Purpose: Ignore a closed pipe
            let _ = writeln!(output, "{answer}");
            // Succeed - Purpose: The file is valid
            Ok(0)
        }
        // Arm for check - Purpose: Read, verify, write
        Command::Check { claim, tolerance_percent, required_fields, tracker_csv, report_file, output_format } => {
            // Conditional block: tolerance out of range - Purpose: Refuse, including not-a-number
            if !(0.0..=100.0).contains(&tolerance_percent) { return Err(error_model_schema("--tolerance_percent must be a number from 0 to 100")); }
            // Conditional block: the report would replace an input - Purpose: Never destroy what was checked
            if report_file.as_ref().is_some_and(|report| [Some(&claim), required_fields.as_ref(), tracker_csv.as_ref()].into_iter().flatten().any(|input| command_line_same_location(report, input))) { return Err(error_model_schema("--report_file must not name an input file")); }
            // Read the claim bytes - Purpose: Within the limit
            let bytes = storage.storage_adapter_read_bytes(&claim, MAXIMUM_JSON_BYTES)?;
            // Parse the claim - Purpose: Strict
            let parsed = claim_parse(&strict_json_checking_read(&bytes, &claim)?)?;
            // Read the fields or take the default - Purpose: Optional file
            let fields = match required_fields { Some(location) => command_line_read_fields(storage, &location)?, None => RequiredFields::default() };
            // Read the tracker rows when given - Purpose: Optional file
            let rows = match tracker_csv { Some(location) => Some(tracker_table_parse(&storage.storage_adapter_read_bytes(&location, MAXIMUM_TRACKER_BYTES)?)?), None => None };
            // Verify - Purpose: The core
            let report = verification_verify(&parsed, &fields, rows.as_deref(), tolerance_percent, &claim);
            // Render - Purpose: Chosen form
            let text = match output_format { OutputFormat::Json => report_writer_json(&report), OutputFormat::Text => report_writer_text(&report) };
            // Conditional block: where the report goes - Purpose: A file or standard output
            match report_file {
                // Arm for a file - Purpose: Through storage
                Some(location) => storage.storage_adapter_write_bytes(&location, text.as_bytes())?,
                // Arm for the screen - Purpose: Ignore a closed pipe
                None => { let _ = output.write_all(text.as_bytes()); }
            }
            // Choose the code - Purpose: One means a finding
            Ok(if report.status == "finding" { 1 } else { 0 })
        }
    }
}

// Define a function called command_line_execute with arguments, storage and two streams - Purpose: The whole program as a testable function
pub fn command_line_execute(argv: &[String], storage: &dyn StorageAdapter, output: &mut dyn std::io::Write, error: &mut dyn std::io::Write) -> i32 {
    // Conditional block: parse the arguments - Purpose: Help and version succeed, mistakes are code two
    let arguments = match Arguments::try_parse_from(argv) {
        // Arm for good arguments - Purpose: Continue
        Ok(arguments) => arguments,
        // Arm for help, version or a mistake - Purpose: Print where it belongs
        Err(problem) => {
            // Choose the stream - Purpose: Help is output, mistakes are errors
            let stream: &mut dyn std::io::Write = if problem.use_stderr() { error } else { output };
            // Print the message - Purpose: Ignore a closed pipe
            let _ = write!(stream, "{}", problem.render());
            // Return the code - Purpose: Zero for help, two for mistakes
            return problem.exit_code();
        }
    };
    // Run and report failures - Purpose: One line per failure
    command_line_run(arguments.command, storage, output).unwrap_or_else(|failure| {
        // Print the message - Purpose: Cleaned of control characters
        let _ = writeln!(error, "emissions_report_verifier: {}", crate::report_writer::report_writer_clean(&failure.message));
        // Return the code - Purpose: Two, three or four
        failure.exit_code
    })
}
