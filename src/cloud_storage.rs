// Import the error helper - Purpose: Every storage failure is unreadable input
use crate::error_model::{error_model_unreadable, Outcome};
// Import the adapter trait and the local adapter - Purpose: Local paths keep their behavior
use crate::storage_adapter::{LocalStorage, StorageAdapter};
// Import the stream helper - Purpose: Read an object piece by piece
use futures::TryStreamExt;
// Import the object store pieces - Purpose: One open source interface for all three platforms
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define the structure called CloudLocation - Purpose: The parts of a cloud address
pub struct CloudLocation { pub scheme: &'static str, pub container: String, pub account: Option<String>, pub path: String }

// Define a function called cloud_storage_parse_location with a location - Purpose: Split an address, or say it is a local path
pub fn cloud_storage_parse_location(location: &str) -> Outcome<Option<CloudLocation>> {
    // Conditional block: no scheme - Purpose: A local path
    let Some((scheme, rest)) = location.split_once("://") else { return Ok(None) };
    // Define the refusal - Purpose: One message form
    let refuse = |why: &str| error_model_unreadable(&format!("the location {location} {why}"));
    // Accept the three schemes only - Purpose: Never guess a platform
    let scheme = match scheme { "gs" => "gs", "s3" => "s3", "abfss" => "abfss", _ => return Err(refuse("has an unknown scheme; use gs, s3, abfss or a local path")) };
    // Split the authority from the path - Purpose: Both are needed
    let (authority, path) = rest.split_once('/').ok_or_else(|| refuse("names no object"))?;
    // Split an Azure long form - Purpose: container@account.dfs.core.windows.net
    let (container, account) = match authority.split_once('@') {
        // Arm for the long form on Azure - Purpose: The host must be the data lake host
        Some((container, host)) if scheme == "abfss" => (container, Some(host.strip_suffix(".dfs.core.windows.net").filter(|account| !account.is_empty() && !account.contains('.')).ok_or_else(|| refuse("must name an account.dfs.core.windows.net host"))?.to_string())),
        // Arm for an at sign elsewhere - Purpose: Refuse
        Some(_) => return Err(refuse("may not hold an at sign")),
        // Arm for the short form - Purpose: The account comes from the environment
        None => (authority, None),
    };
    // Conditional block: empty or dotted parts - Purpose: Refuse odd paths
    if container.is_empty() || path.split('/').any(|segment| matches!(segment, "" | "." | "..")) { return Err(refuse("has an empty or dotted part")); }
    // Return the parts - Purpose: Ready to open
    Ok(Some(CloudLocation { scheme, container: container.to_string(), account, path: path.to_string() }))
}

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace the platform with a stand-in
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: One store for the container of a location
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called EnvironmentStoreFactory - Purpose: The real factory, using each platform's standard credential search
pub struct EnvironmentStoreFactory;

// Define a function called cloud_storage_setup_error with a location - Purpose: A setup failure without copying library text that could name credentials
#[allow(dead_code)]
// Apply the attribute below to the next item - Purpose: A build without platform features never calls it
fn cloud_storage_setup_error(location: &CloudLocation) -> crate::error_model::ToolError {
    // Build the error - Purpose: Name the address form and container
    error_model_unreadable(&format!("the store for {}://{} could not be set up; check the standard credentials and settings", location.scheme, location.container))
}

// Implement the real factory - Purpose: One arm per platform, each present only with its feature
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: Choose by scheme
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Conditional block: choose by scheme - Purpose: Three platforms
        match location.scheme {
            // Apply the attribute below to the next item - Purpose: Only with the Google feature
            #[cfg(feature = "google_cloud")]
            // Arm for Google Cloud - Purpose: gs addresses
            "gs" => {
                // Start from the environment - Purpose: Standard credential search
                let mut builder = object_store::gcp::GoogleCloudStorageBuilder::from_env();
                // Conditional block: the standard emulator variable is set - Purpose: A local look-alike needs no real credential
                if let Some(host) = std::env::var("STORAGE_EMULATOR_HOST").ok().map(|host| host.trim().to_string()).filter(|host| !host.is_empty()) {
                    // Add a scheme when missing - Purpose: A bare host and port is the convention
                    let base = if host.contains("://") { host } else { format!("http://{host}") };
                    // Make a placeholder credential - Purpose: Stops any search for a real one
                    let placeholder = object_store::gcp::GcpCredential { bearer: "emulator-placeholder".to_string() };
                    // Point the builder at the look-alike - Purpose: No signing
                    builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(Arc::new(object_store::StaticCredentialProvider::new(placeholder)));
                }
                // Build the store - Purpose: Return it
                Ok(Arc::new(builder.with_bucket_name(&location.container).build().map_err(|_| cloud_storage_setup_error(location))?))
            }
            // Apply the attribute below to the next item - Purpose: Only with the Amazon feature
            #[cfg(feature = "amazon_web_services")]
            // Arm for Amazon - Purpose: s3 addresses with the standard variables
            "s3" => Ok(Arc::new(object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map_err(|_| cloud_storage_setup_error(location))?)),
            // Apply the attribute below to the next item - Purpose: Only with the Azure feature
            #[cfg(feature = "microsoft_azure")]
            // Arm for Azure - Purpose: abfss addresses
            "abfss" => {
                // Start from the environment - Purpose: Standard credential search
                let mut builder = object_store::azure::MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
                // Conditional block: the address names the account - Purpose: It wins over the environment
                if let Some(account) = &location.account { builder = builder.with_account(account); }
                // Build the store - Purpose: Return it
                Ok(Arc::new(builder.build().map_err(|_| cloud_storage_setup_error(location))?))
            }
            // Arm for a platform that was not built - Purpose: Say which feature is missing
            other => Err(error_model_unreadable(&format!("addresses starting {other}:// need the matching cloud feature (google_cloud, amazon_web_services or microsoft_azure)"))),
        }
    }
}

// Define the structure called CloudStorage - Purpose: Serve local paths and cloud addresses through one adapter
pub struct CloudStorage { factory: Box<dyn CloudStoreFactory>, runtime: tokio::runtime::Runtime }

// Implement the helpers - Purpose: Keep the trait short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter and its small runtime
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build a one thread runtime - Purpose: Make the asynchronous calls wait
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_unreadable("the runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Ready
        Ok(CloudStorage { factory, runtime })
    }

    // Define a function called cloud_storage_target with a parsed location - Purpose: Open its store and path
    fn cloud_storage_target(&self, parsed: &CloudLocation) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
        // Parse the path - Purpose: The store rejects odd characters
        let path = ObjectPath::parse(&parsed.path).map_err(|_| error_model_unreadable("the object path holds characters the store cannot accept"))?;
        // Open the store - Purpose: Through the factory
        Ok((self.factory.cloud_storage_open_store(parsed)?, path))
    }
}

// Define a function called cloud_storage_failure with a verb, a location and an error - Purpose: A safe reason without library text
fn cloud_storage_failure(verb: &str, location: &str, error: &object_store::Error) -> crate::error_model::ToolError {
    // Choose the reason - Purpose: Three plain cases
    let reason = match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied", _ => "the store could not be reached or refused the request" };
    // Build the error - Purpose: Exit code three
    error_model_unreadable(&format!("cannot {verb} {location}: {reason}"))
}

// Implement the adapter - Purpose: Local paths go to the local adapter
impl StorageAdapter for CloudStorage {
    // Define reading - Purpose: Stop as soon as the limit is passed
    fn storage_adapter_read_bytes(&self, location: &str, maximum_bytes: u64) -> Outcome<Vec<u8>> {
        // Conditional block: a local path - Purpose: Unchanged behavior
        let Some(parsed) = cloud_storage_parse_location(location)? else { return LocalStorage.storage_adapter_read_bytes(location, maximum_bytes) };
        // Open the target - Purpose: Store and path
        let (store, path) = self.cloud_storage_target(&parsed)?;
        // Run the download - Purpose: Block until done
        self.runtime.block_on(async {
            // Start the stream - Purpose: Map failures
            let mut stream = store.get(&path).await.map_err(|error| cloud_storage_failure("read", location, &error))?.into_stream();
            // Create the buffer - Purpose: Hold the bytes
            let mut bytes = Vec::new();
            // Loop block: add each piece and check the limit - Purpose: Bound memory without trusting the reported size
            while let Some(piece) = stream.try_next().await.map_err(|error| cloud_storage_failure("read", location, &error))? {
                // Keep the piece - Purpose: In order
                bytes.extend_from_slice(&piece);
                // Conditional block: too large - Purpose: Stop
                if bytes.len() as u64 > maximum_bytes { return Err(error_model_unreadable(&format!("{location} is larger than {maximum_bytes} bytes"))); }
            }
            // Return the bytes - Purpose: Complete object
            Ok(bytes)
        })
    }
    // Define writing - Purpose: Store one object
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: a local path - Purpose: Unchanged behavior
        let Some(parsed) = cloud_storage_parse_location(location)? else { return LocalStorage.storage_adapter_write_bytes(location, bytes) };
        // Open the target - Purpose: Store and path
        let (store, path) = self.cloud_storage_target(&parsed)?;
        // Upload - Purpose: Map failures
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| cloud_storage_failure("write", location, &error))
    }
}
