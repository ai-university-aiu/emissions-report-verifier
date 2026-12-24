// Import the error helpers - Purpose: Every storage failure is unreadable input
use crate::error_model::{error_model_unreadable, Outcome};
// Import the reader trait - Purpose: Read with a limit
use std::io::Read;

// Define the trait called StorageAdapter - Purpose: The one door between the tool and stored bytes
pub trait StorageAdapter {
    // Declare reading - Purpose: Fetch a whole object no larger than the limit
    fn storage_adapter_read_bytes(&self, location: &str, maximum_bytes: u64) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Store bytes as one object
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the structure called LocalStorage - Purpose: The adapter for the local file system
pub struct LocalStorage;

// Implement the adapter - Purpose: Plain files
impl StorageAdapter for LocalStorage {
    // Define reading - Purpose: Read at most one byte past the limit so that growth is noticed
    fn storage_adapter_read_bytes(&self, location: &str, maximum_bytes: u64) -> Outcome<Vec<u8>> {
        // Refuse cloud addresses - Purpose: This build cannot reach them
        storage_adapter_refuse_address(location)?;
        // Look at the object - Purpose: Only a regular file is read
        let metadata = std::fs::metadata(location).map_err(|_| error_model_unreadable(&format!("cannot read {location}")))?;
        // Conditional block: not a regular file - Purpose: Devices and folders are refused
        if !metadata.is_file() { return Err(error_model_unreadable(&format!("cannot read {location}: not a regular file"))); }
        // Open the file - Purpose: Start reading
        let file = std::fs::File::open(location).map_err(|_| error_model_unreadable(&format!("cannot read {location}")))?;
        // Create the buffer - Purpose: Hold the bytes
        let mut bytes = Vec::new();
        // Read up to one past the limit - Purpose: Bound memory
        file.take(maximum_bytes.saturating_add(1)).read_to_end(&mut bytes).map_err(|_| error_model_unreadable(&format!("cannot read {location}")))?;
        // Conditional block: too large - Purpose: Enforce the limit
        if bytes.len() as u64 > maximum_bytes { return Err(error_model_unreadable(&format!("{location} is larger than {maximum_bytes} bytes"))); }
        // Return the bytes - Purpose: Hand them to the caller
        Ok(bytes)
    }
    // Define writing - Purpose: Write the whole file
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Refuse cloud addresses - Purpose: Never create a folder named after one
        storage_adapter_refuse_address(location)?;
        // Write the file - Purpose: Failures are exit code three
        std::fs::write(location, bytes).map_err(|_| error_model_unreadable(&format!("cannot write {location}")))
    }
}

// Define a function called storage_adapter_refuse_address with a location - Purpose: Say plainly that an address form needs another build
fn storage_adapter_refuse_address(location: &str) -> Outcome<()> {
    // Conditional block: the location names a scheme - Purpose: Addresses hold a colon and two slashes
    if location.contains("://") { return Err(error_model_unreadable(&format!("the location {location} needs a build with the matching cloud feature (google_cloud, amazon_web_services or microsoft_azure)"))); }
    // Accept a plain path - Purpose: Continue
    Ok(())
}
