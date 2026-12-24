// Import the error helpers - Purpose: Malformed is unreadable, a repeated key is a schema error
use crate::error_model::{error_model_schema, error_model_unreadable, Outcome};
// Import the deserialization traits - Purpose: Build the value while watching keys
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
// Import the JSON value types - Purpose: The result of the read
use serde_json::{Map, Number, Value};

// Define the marker text - Purpose: Tell a repeated key apart from malformed text
const REPEATED_KEY_MARKER: &str = "repeated key";

// Define the structure called StrictValue - Purpose: The seed that reads one value strictly
struct StrictValue;

// Implement the seed - Purpose: Ask the parser for whatever comes next
impl<'de> DeserializeSeed<'de> for StrictValue {
    // Name the result - Purpose: An ordinary JSON value
    type Value = Value;
    // Define deserializing - Purpose: Visit any kind
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> { deserializer.deserialize_any(self) }
}

// Implement the visitor - Purpose: One method per JSON kind
impl<'de> Visitor<'de> for StrictValue {
    // Name the result - Purpose: An ordinary JSON value
    type Value = Value;
    // Define the expectation text - Purpose: Required by the trait
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result { formatter.write_str("a JSON value") }
    // Define booleans - Purpose: Keep as is
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> { Ok(Value::Bool(value)) }
    // Define signed numbers - Purpose: Keep as is
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> { Ok(Value::Number(value.into())) }
    // Define unsigned numbers - Purpose: Keep as is
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> { Ok(Value::Number(value.into())) }
    // Define decimal numbers - Purpose: Keep finite numbers
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> { Ok(Number::from_f64(value).map_or(Value::Null, Value::Number)) }
    // Define text - Purpose: Keep as is
    fn visit_str<E>(self, value: &str) -> Result<Value, E> { Ok(Value::String(value.to_string())) }
    // Define null - Purpose: Keep as is
    fn visit_unit<E>(self) -> Result<Value, E> { Ok(Value::Null) }
    // Define lists - Purpose: Read every element strictly
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        // Create the list - Purpose: Collect elements
        let mut items = Vec::new();
        // Loop block: for each element, keep it - Purpose: In order
        while let Some(item) = sequence.next_element_seed(StrictValue)? { items.push(item); }
        // Return the list - Purpose: Done
        Ok(Value::Array(items))
    }
    // Define objects - Purpose: Refuse a key seen before in the same object
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Create the object - Purpose: Collect entries
        let mut entries = Map::new();
        // Loop block: for each key, check then read - Purpose: Watch for repeats
        while let Some(key) = access.next_key::<String>()? {
            // Conditional block: seen before - Purpose: Name the key
            if entries.contains_key(&key) { return Err(serde::de::Error::custom(format!("{REPEATED_KEY_MARKER} \"{}\"", key.escape_default()))); }
            // Read the value - Purpose: Strictly
            let value = access.next_value_seed(StrictValue)?;
            // Keep the entry - Purpose: Remember the key
            entries.insert(key, value);
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(entries))
    }
}

// Define a function called strict_json_checking_read with bytes and a name - Purpose: Parse a document, refusing repeated keys
pub fn strict_json_checking_read(bytes: &[u8], name: &str) -> Outcome<Value> {
    // Check the syntax of the whole document first - Purpose: Malformed text is reported as unreadable even after a repeated key
    serde_json::from_slice::<serde::de::IgnoredAny>(bytes).map_err(|error| error_model_unreadable(&format!("{name} is not valid JSON: {error}")))?;
    // Create the parser - Purpose: Its depth limit guards against deep nesting
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    // Read strictly - Purpose: Sort the two kinds of failure
    StrictValue.deserialize(&mut deserializer).map_err(|error| {
        // Take the text - Purpose: Look for the marker
        let text = error.to_string();
        // Conditional block: choose the kind - Purpose: Repeats are schema errors
        if text.starts_with(REPEATED_KEY_MARKER) { error_model_schema(&format!("{name}: {text}")) } else { error_model_unreadable(&format!("{name} is not valid JSON: {text}")) }
    })
}
