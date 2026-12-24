// Import the program entry - Purpose: The program only wires the library to the process
use emissions_report_verifier::command_line::command_line_execute;

// Define the main function - Purpose: Run the command and exit with its code
fn main() {
    // Collect the arguments, replacing bytes that are not text - Purpose: Odd arguments must not crash the program
    let argv: Vec<String> = std::env::args_os().map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Silence the default panic message - Purpose: Never print a stack trace by default
    std::panic::set_hook(Box::new(|_| {}));
    // Run and catch a crash - Purpose: An internal error becomes exit code four
    let code = std::panic::catch_unwind(|| main_run(&argv)).unwrap_or_else(|_| {
        // Say what happened - Purpose: One short line
        eprintln!("emissions_report_verifier: internal error: the program stopped unexpectedly");
        // Give the code - Purpose: Four means internal error
        4
    });
    // Exit with the code - Purpose: Report the result to the shell
    std::process::exit(code);
}

// Apply the attribute below to the next item - Purpose: Build this version only when a cloud feature is chosen
#[cfg(feature = "cloud_storage")]
// Define a function called main_run with the arguments - Purpose: Serve every location form and return the exit code
fn main_run(argv: &[String]) -> i32 {
    // Create the cloud adapter - Purpose: It handles local paths and cloud addresses
    match emissions_report_verifier::cloud_storage::CloudStorage::cloud_storage_new(Box::new(emissions_report_verifier::cloud_storage::EnvironmentStoreFactory)) {
        // Arm for success - Purpose: Run the command
        Ok(storage) => command_line_execute(argv, &storage, &mut std::io::stdout(), &mut std::io::stderr()),
        // Arm for failure - Purpose: Report it
        Err(error) => { eprintln!("emissions_report_verifier: {}", error.message); error.exit_code }
    }
}

// Apply the attribute below to the next item - Purpose: Build this version only when no cloud feature is chosen
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_run with the arguments - Purpose: Use only the local adapter
fn main_run(argv: &[String]) -> i32 {
    // Run with the local adapter - Purpose: No network code in the default build
    command_line_execute(argv, &emissions_report_verifier::storage_adapter::LocalStorage, &mut std::io::stdout(), &mut std::io::stderr())
}
