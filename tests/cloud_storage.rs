// Build these tests only with a cloud feature - Purpose: The default build has no cloud code to test
#![cfg(feature = "cloud_storage")]
// Declare the shared helpers - Purpose: Reuse the command runner
mod common;
// Import the helper - Purpose: Run commands
use common::run_program;
// Import the cloud adapter - Purpose: The code under test
use emissions_report_verifier::cloud_storage::{cloud_storage_parse_location, CloudLocation, CloudStorage, CloudStoreFactory};
// Import the error type - Purpose: The factory signature
use emissions_report_verifier::error_model::Outcome;
// Import the storage trait - Purpose: Call the adapter
use emissions_report_verifier::storage_adapter::StorageAdapter;
// Import the memory store - Purpose: A stand-in platform
use object_store::{memory::InMemory, ObjectStore};
// Import shared pointers - Purpose: Stores are shared
use std::sync::Arc;

// Define the structure called MemoryFactory - Purpose: Every container is the same memory store
struct MemoryFactory(Arc<InMemory>);

// Implement the factory - Purpose: No network at all
impl CloudStoreFactory for MemoryFactory {
    // Define opening - Purpose: Share the store
    fn cloud_storage_open_store(&self, _location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> { Ok(self.0.clone()) }
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: The three address forms parse and odd paths are refused
fn test_address_forms() {
    // Read an Azure long form - Purpose: The account is taken from the host
    let azure = cloud_storage_parse_location("abfss://box@acct.dfs.core.windows.net/a/b.json").unwrap().unwrap();
    // Check the parts - Purpose: Container, account and path
    assert_eq!((azure.scheme, azure.container.as_str(), azure.account.as_deref(), azure.path.as_str()), ("abfss", "box", Some("acct"), "a/b.json"));
    // A plain path is not a cloud location - Purpose: It stays local
    assert!(cloud_storage_parse_location("folder/claim.json").unwrap().is_none());
    // Loop block: refused forms - Purpose: Exit code three
    for location in ["s3://", "s3://bucket", "s3://bucket/", "s3://bucket/a//b", "gs://bucket/../b", "ftp://host/a", "abfss://box@acct.example.com/a"] { assert!(cloud_storage_parse_location(location).is_err(), "{location}"); }
}

// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Whole commands work against stored objects, with the size limit and missing objects
fn test_check_reads_and_writes_cloud_objects() {
    // Build the adapter - Purpose: Over the memory store
    let storage = CloudStorage::cloud_storage_new(Box::new(MemoryFactory(Arc::new(InMemory::new())))).unwrap();
    // Store a claim - Purpose: Through the adapter
    storage.storage_adapter_write_bytes("s3://bucket/claim.json", &std::fs::read("examples/claim_mismatch.json").unwrap()).unwrap();
    // Check it and write the report - Purpose: A finding
    assert_eq!(run_program(&storage, &["check", "--claim", "s3://bucket/claim.json", "--report_file", "s3://bucket/report.json"]).0, 1);
    // Read the report back - Purpose: It was stored
    assert!(String::from_utf8(storage.storage_adapter_read_bytes("s3://bucket/report.json", 1 << 20).unwrap()).unwrap().contains("mismatch"));
    // The size limit applies - Purpose: Exit code three
    assert_eq!(storage.storage_adapter_read_bytes("s3://bucket/report.json", 10).unwrap_err().exit_code, 3);
    // A missing object is unreadable - Purpose: Exit code three
    assert_eq!(run_program(&storage, &["check", "--claim", "gs://bucket/absent.json"]).0, 3);
}
