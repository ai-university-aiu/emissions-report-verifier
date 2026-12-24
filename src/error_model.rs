// Declare the structure called ToolError - Purpose: Every failure carries its exit code and one plain message
#[derive(Debug)]
// Define the structure - Purpose: The command line prints the message and returns the code
pub struct ToolError {
    // Field of the exit code - Purpose: Two, three or four
    pub exit_code: i32,
    // Field of the message - Purpose: What went wrong
    pub message: String,
}

// Define the type called Outcome - Purpose: Shorten every fallible signature
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_schema with a message - Purpose: A configuration or schema error, exit code two
pub fn error_model_schema(message: &str) -> ToolError {
    // Build the error - Purpose: Code two
    ToolError { exit_code: 2, message: message.to_string() }
}

// Define a function called error_model_unreadable with a message - Purpose: Unreadable input, exit code three
pub fn error_model_unreadable(message: &str) -> ToolError {
    // Build the error - Purpose: Code three
    ToolError { exit_code: 3, message: message.to_string() }
}
