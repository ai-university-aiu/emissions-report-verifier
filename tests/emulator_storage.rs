// Build these tests only with a cloud feature - Purpose: The default build has no cloud code to test
#![cfg(feature = "cloud_storage")]
// Import the command runner for the process - Purpose: Run the real program with the standard variables
use std::process::Command;

// Define a function called curl with arguments - Purpose: Talk to a loopback emulator and return the status code
fn curl(arguments: &[&str]) -> String {
    // Run curl - Purpose: Only loopback addresses are ever passed in
    let output = Command::new("curl").args(["-s", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}"]).args(arguments).output().expect("curl is needed");
    // Return the code - Purpose: As text
    String::from_utf8_lossy(&output.stdout).into_owned()
}

// Define a function called enabled with a port - Purpose: Run only when asked and when the emulator answers
fn enabled(port: u16) -> bool {
    // Conditional block: the switch is off - Purpose: A plain cargo test never uses the network
    if std::env::var("EMULATOR_TESTS").as_deref() != Ok("1") { println!("SKIPPED: set EMULATOR_TESTS=1"); return false; }
    // Demand an answer - Purpose: A silent skip would hide that nothing ran
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "no emulator on port {port}");
    // Run the test - Purpose: Both conditions hold
    true
}

// Define a function called program with variables and arguments - Purpose: Run the built program and return its code and standard error
fn program(variables: &[(&str, &str)], arguments: &[&str]) -> (i32, String) {
    // Run the program - Purpose: Exactly as a user would
    let output = Command::new(env!("CARGO_BIN_EXE_emissions_report_verifier")).args(arguments).envs(variables.iter().copied()).output().unwrap();
    // Return both - Purpose: Assert on them
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stderr).into_owned())
}

// Define the Amazon variables - Purpose: Dummy credentials for the look-alike
const AMAZON: [(&str, &str); 5] = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "test"), ("AWS_SECRET_ACCESS_KEY", "test")];

// Apply the attribute below to the next item - Purpose: Only with the Amazon feature
#[cfg(feature = "amazon_web_services")]
// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Write a report and read it back through the real Amazon adapter against moto
fn test_amazon_emulator_round_trip() {
    // Conditional block: not asked for - Purpose: Skip
    if !enabled(5001) { return; }
    // Name a private bucket - Purpose: Unique to this tool and run
    let bucket = format!("emissions-report-verifier-{}", std::process::id());
    // Create it - Purpose: The emulator needs it first
    assert_eq!(curl(&["-X", "PUT", &format!("http://127.0.0.1:5001/{bucket}")]), "200");
    // Write a report to the bucket - Purpose: The finding code shows the run completed
    let (code, error) = program(&AMAZON, &["check", "--claim", "examples/claim_mismatch.json", "--report_file", &format!("s3://{bucket}/report.json")]);
    // Check the write - Purpose: One means a finding
    assert_eq!(code, 1, "{error}");
    // Upload a claim by running validate on a stored file - Purpose: Read through the adapter
    assert_eq!(curl(&["-X", "PUT", "-H", "Content-Type: application/json", "--data-binary", "@examples/fields.json", &format!("http://127.0.0.1:5001/{bucket}/fields.json")]), "200");
    // Read it back - Purpose: Success proves the read path
    let (code, error) = program(&AMAZON, &["validate", "--required_fields", &format!("s3://{bucket}/fields.json")]);
    // Check the read - Purpose: Valid
    assert_eq!(code, 0, "{error}");
    // The stored report reads as a claim file and is refused - Purpose: Proves the written bytes arrived
    assert_eq!(program(&AMAZON, &["check", "--claim", &format!("s3://{bucket}/report.json")]).0, 2);
    // Loop block: clean up with signed requests and check each - Purpose: The emulator refuses an unsigned removal, and the shared emulator is left as found
    for object in ["/report.json", "/fields.json", ""] { assert_eq!(curl(&["--aws-sigv4", "aws:amz:us-east-1:s3", "--user", "test:test", "-X", "DELETE", &format!("http://127.0.0.1:5001/{bucket}{object}")]), "204", "{object}"); }
}

// Apply the attribute below to the next item - Purpose: Only with the Google feature
#[cfg(feature = "google_cloud")]
// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Read through the real Google adapter against fake-gcs-server
fn test_google_emulator_read() {
    // Conditional block: not asked for - Purpose: Skip
    if !enabled(4443) { return; }
    // Name a private bucket - Purpose: Unique to this tool and run
    let bucket = format!("emissions-report-verifier-{}", std::process::id());
    // Create it through the emulator's JSON interface - Purpose: The adapter cannot make buckets
    assert_eq!(curl(&["-X", "POST", "-H", "Content-Type: application/json", "-d", &format!("{{\"name\":\"{bucket}\"}}"), "http://127.0.0.1:4443/storage/v1/b?project=test"]), "200");
    // Seed one object the same way - Purpose: This emulator refuses the adapter's upload
    assert_eq!(curl(&["-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@examples/fields.json", &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name=fields.json")]), "200");
    // Read it through the program - Purpose: The read path
    let (code, error) = program(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &["validate", "--required_fields", &format!("gs://{bucket}/fields.json")]);
    // Check the read - Purpose: Valid
    assert_eq!(code, 0, "{error}");
    // Loop block: clean up - Purpose: Leave the shared emulator as found
    for object in ["/o/fields.json", ""] { let code = curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}{object}")]); assert!(code == "200" || code == "204", "{object} {code}"); }
}

// Apply the attribute below to the next item - Purpose: Only with the Azure feature
#[cfg(feature = "microsoft_azure")]
// Mark as a test - Purpose: Run under the harness
#[test]
// Define the test - Purpose: Write and read through the real Azure adapter against Azurite
fn test_azure_emulator_round_trip() {
    // Conditional block: not asked for - Purpose: Skip
    if !enabled(10000) { return; }
    // Name a private container - Purpose: Unique to this tool and run
    let container = format!("emissions-report-verifier-{}", std::process::id());
    // Create it through the store client of Azurite's public development account - Purpose: A signed request is needed
    azure_container("PUT", &container);
    // Write a report - Purpose: The finding code shows the run completed
    let (code, error) = program(&[("AZURE_STORAGE_USE_EMULATOR", "true")], &["check", "--claim", "examples/claim_mismatch.json", "--report_file", &format!("abfss://{container}/report.json")]);
    // Check the write - Purpose: One means a finding
    assert_eq!(code, 1, "{error}");
    // Read it back as a claim, which is refused by its shape - Purpose: Proves the bytes arrived and were read
    let (code, error) = program(&[("AZURE_STORAGE_USE_EMULATOR", "true")], &["check", "--claim", &format!("abfss://{container}/report.json")]);
    // Check the read - Purpose: A schema refusal, not an unreadable one
    assert_eq!(code, 2, "{error}");
    // Remove the container - Purpose: Leave the shared emulator as found
    azure_container("DELETE", &container);
}

// Apply the attribute below to the next item - Purpose: Only with the Azure feature
#[cfg(feature = "microsoft_azure")]
// Define a function called azure_container with a method and a name - Purpose: Send one signed request with the public Azurite development key
fn azure_container(method: &str, container: &str) {
    // Define the small script - Purpose: The standard library of Python signs the request
    let script = r#"
# Import the standard pieces - Purpose: Sign and send without extra packages
import sys, hmac, hashlib, base64, email.utils, urllib.request
# The published Azurite development key, not a secret
# Set the published key - Purpose: Azurite accepts it
key = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw=="
# Read the arguments and the clock - Purpose: The signature covers them
method, name, date = sys.argv[1], sys.argv[2], email.utils.formatdate(usegmt=True)
# Build the text to sign - Purpose: The documented shared key form
text = method + "\n\n\n\n\n\n\n\n\n\n\n\nx-ms-date:" + date + "\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/" + name + "\nrestype:container"
# Sign the text - Purpose: Keyed hash
signature = base64.b64encode(hmac.new(base64.b64decode(key), text.encode(), hashlib.sha256).digest()).decode()
# Build the request - Purpose: With the signature
request = urllib.request.Request("http://127.0.0.1:10000/devstoreaccount1/" + name + "?restype=container", data=b"", method=method, headers={"x-ms-date": date, "x-ms-version": "2021-08-06", "Content-Type": "", "Authorization": "SharedKey devstoreaccount1:" + signature})
# Send it - Purpose: An error status raises
urllib.request.urlopen(request, timeout=30)
"#;
    // Run it - Purpose: Fail loudly if the container request fails
    assert!(Command::new("python3").args(["-I", "-c", script, method, container]).status().unwrap().success());
}
