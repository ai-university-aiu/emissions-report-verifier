// Import the error type - Purpose: The stand-in storage reports the same failures as the real one
use emissions_report_verifier::error_model::{error_model_unreadable, Outcome};
// Import the storage trait - Purpose: The stand-in plays the part of the disk
use emissions_report_verifier::storage_adapter::StorageAdapter;
// Import interior mutability - Purpose: Writes must be recorded through a shared reference
use std::cell::RefCell;
// Import the ordered map - Purpose: Hold the pretend files by name
use std::collections::BTreeMap;

// Declare the stand-in storage - Purpose: London School tests watch what the program asks of storage
// Apply the attribute below to the next item - Purpose: Not every test program uses every helper
#[allow(dead_code)]
// Apply the attribute below to the next item - Purpose: Start with no files
#[derive(Default)]
// Define the structure - Purpose: Pretend files plus a diary of requests
pub struct StandInStorage {
    // Field of pretend files - Purpose: What can be read and what was written
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Field of requests - Purpose: The order of reads and writes
    pub diary: RefCell<Vec<String>>,
}

// Implement the trait - Purpose: Answer like a disk
impl StorageAdapter for StandInStorage {
    // Define reading - Purpose: Serve a pretend file within the limit
    fn storage_adapter_read_bytes(&self, location: &str, maximum_bytes: u64) -> Outcome<Vec<u8>> {
        // Note the request - Purpose: Tests check which files were asked for
        self.diary.borrow_mut().push(format!("read {location}"));
        // Find the file - Purpose: A missing file is unreadable input
        let bytes = self.files.borrow().get(location).cloned().ok_or_else(|| error_model_unreadable(&format!("cannot read {location}")))?;
        // Conditional block: enforce the limit - Purpose: Behave like the real adapter
        if bytes.len() as u64 > maximum_bytes { return Err(error_model_unreadable("too large")); }
        // Return the bytes - Purpose: Hand them to the program
        Ok(bytes)
    }
    // Define writing - Purpose: Record what the program stored
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Note the request - Purpose: Tests check the write happened
        self.diary.borrow_mut().push(format!("write {location}"));
        // Keep the bytes - Purpose: Tests inspect them
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Report success - Purpose: The write worked
        Ok(())
    }
}

// Define a function called run_program with storage and arguments - Purpose: Run one command and capture the code and both streams
pub fn run_program(storage: &dyn StorageAdapter, arguments: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: The program name comes first
    let argv: Vec<String> = std::iter::once("emissions_report_verifier").chain(arguments.iter().copied()).map(str::to_string).collect();
    // Create the capture buffers - Purpose: Read what was printed
    let (mut output, mut error) = (Vec::new(), Vec::new());
    // Run the command - Purpose: The same entry point as the real program
    let code = emissions_report_verifier::command_line::command_line_execute(&argv, storage, &mut output, &mut error);
    // Return everything - Purpose: Tests assert on it
    (code, String::from_utf8_lossy(&output).into_owned(), String::from_utf8_lossy(&error).into_owned())
}

// Define a function called stand_in_with with pairs of names and texts - Purpose: Build a stand-in disk in one line
// Apply the attribute below to the next item - Purpose: Not every test program uses every helper
#[allow(dead_code)]
// Define the function itself - Purpose: Take name and text pairs and give back the disk
pub fn stand_in_with(files: &[(&str, &str)]) -> StandInStorage {
    // Start empty - Purpose: Fill it next
    let storage = StandInStorage::default();
    // Loop block: add each file - Purpose: Fill the pretend disk
    for (name, text) in files { storage.files.borrow_mut().insert(name.to_string(), text.as_bytes().to_vec()); }
    // Return the disk - Purpose: Ready to use
    storage
}
