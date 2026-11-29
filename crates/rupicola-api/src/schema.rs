//! Minimal JSON Schema generation for API and MCP tool inputs.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

/// A type that can describe its JSON shape for MCP tool `inputSchema`s.
pub trait JsonSchema {
    /// Returns the JSON Schema object describing this type.
    fn json_schema() -> Value;
}

impl JsonSchema for String {
    fn json_schema() -> Value {
        json!({"type": "string"})
    }
}

impl JsonSchema for bool {
    fn json_schema() -> Value {
        json!({"type": "boolean"})
    }
}

impl JsonSchema for f64 {
    fn json_schema() -> Value {
        json!({"type": "number"})
    }
}

impl JsonSchema for i32 {
    fn json_schema() -> Value {
        json!({"type": "integer"})
    }
}

impl JsonSchema for i64 {
    fn json_schema() -> Value {
        json!({"type": "integer"})
    }
}

impl JsonSchema for u32 {
    fn json_schema() -> Value {
        json!({"type": "integer", "minimum": 0})
    }
}

impl JsonSchema for u64 {
    fn json_schema() -> Value {
        json!({"type": "integer", "minimum": 0})
    }
}

impl JsonSchema for usize {
    fn json_schema() -> Value {
        json!({"type": "integer", "minimum": 0})
    }
}

impl JsonSchema for Value {
    fn json_schema() -> Value {
        json!({})
    }
}

impl<T: JsonSchema> JsonSchema for Option<T> {
    fn json_schema() -> Value {
        T::json_schema()
    }
}

impl<T: JsonSchema> JsonSchema for Vec<T> {
    fn json_schema() -> Value {
        json!({"type": "array", "items": T::json_schema()})
    }
}

impl<T: JsonSchema, const N: usize> JsonSchema for [T; N] {
    fn json_schema() -> Value {
        json!({"type": "array", "items": T::json_schema(), "minItems": N, "maxItems": N})
    }
}

impl<T: JsonSchema> JsonSchema for BTreeMap<String, T> {
    fn json_schema() -> Value {
        json!({"type": "object", "additionalProperties": T::json_schema()})
    }
}

impl<T: JsonSchema, S: std::hash::BuildHasher> JsonSchema for HashMap<String, T, S> {
    fn json_schema() -> Value {
        json!({"type": "object", "additionalProperties": T::json_schema()})
    }
}

/// Inserts a field's `properties` and `required` entries from a flattened [`JsonSchema`]
/// object into `props` and `required`.
pub fn merge_flattened(props: &mut Map<String, Value>, required: &mut Vec<String>, sub: &Value) {
    if let Some(sub_props) = sub.get("properties").and_then(Value::as_object) {
        for (key, val) in sub_props {
            props.insert(key.clone(), val.clone());
        }
    }
    if let Some(sub_req) = sub.get("required").and_then(Value::as_array) {
        for item in sub_req {
            if let Some(name) = item.as_str() {
                let owned = name.to_owned();
                if !required.contains(&owned) {
                    required.push(owned);
                }
            }
        }
    }
}
