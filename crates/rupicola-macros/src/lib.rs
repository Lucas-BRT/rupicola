//! Procedural macros for the Rupicola workspace.
//!
//! - [`RowInto`]: generates `From<Row>` / `TryFrom<Row>` conversions for SQLite row structs.
//! - [`JsonSchema`]: generates `rupicola_api::JsonSchema` implementations for API DTOs.
//! - [`NewType`]: generates the accessors, conversions and validation of a wrapper type.
//! - [`McpTools`]: generates `Call::catalog()`, `Call::TOOL_NAMES`, and `Call::run()` from the
//!   `Call` enum so MCP tool schemas, descriptions, and dispatch stay in one place.

mod json_schema;
mod mcp_tools;
mod newtype;
mod row_into;

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

/// Generates `From<Self> for Target` or `TryFrom<Self> for Target` on a database row struct.
///
/// Struct attributes:
/// - `#[row(into = Target)]` — generates `impl From<Self> for Target`
/// - `#[row(try_into = Target, error = ApiError)]` — generates `impl TryFrom<Self> for Target`
///   (`error` defaults to `crate::domain::ApiError`)
/// - `#[row(nest(field = NestedType, ...))]` — builds a nested struct field from row fields
///   tagged with `#[row(group = field)]`
/// - `#[row(extra(field = expr, ...))]` — sets additional target fields not present on `Self`
///
/// Field attributes:
/// - `#[row(rename = "target")]` — maps to a differently named field on `Target`
/// - `#[row(group = field)]` — places the field inside the nested struct declared via `nest(...)`
/// - `#[row(parse)]` — parses a `String` column via `FromStr`
/// - `#[row(opt_parse)]` — parses an `Option<String>` column via `FromStr`
/// - `#[row(json)]` — deserializes a `String` JSON column via `serde_json::from_str`
/// - `#[row(try_from)]` — converts via `TryFrom::try_from`
#[proc_macro_derive(RowInto, attributes(row))]
pub fn derive_row_into(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    row_into::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates `impl rupicola_api::JsonSchema` for structs and `#[serde(tag = "...")]` enums.
///
/// Honors `#[serde(rename = "...")]`, `#[serde(default)]`, `#[serde(flatten)]`,
/// `#[serde(skip)]`, `Option<T>`, and doc comments (`description`).
///
/// Field attributes:
/// - `#[schema(min = expr)]` / `#[schema(max = expr)]` — sets numeric bounds
/// - `#[schema(with = path)]` — delegates schema generation to a custom `fn() -> Value`
#[proc_macro_derive(JsonSchema, attributes(schema))]
pub fn derive_json_schema(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    json_schema::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates the boilerplate of a one-field wrapper. Pair it with `#[serde(transparent)]`.
///
/// By default the struct wraps a `String` and converts infallibly from strings.
///
/// Struct attributes:
/// - `#[newtype(validate = path)]` — `path: fn(&str) -> Result<(), &'static str>`; replaces
///   the infallible conversions with `parse`/`TryFrom`/`FromStr` and a validating
///   `Deserialize` (so do not derive `Deserialize`)
/// - `#[newtype(redact)]` — redacting `Debug` and no `Display` (so do not derive `Debug`);
///   not bindable in queries unless `#[newtype(sql)]` is added
/// - `#[newtype(numeric)]` — wraps an integer with `new`/`get`/`From`/`Display`/`FromStr`
///
/// With the deriving crate's `sqlx` feature on, the wrapper also gets `Type` and `Encode`
/// for SQLite. Only one with neither `validate` nor `redact` gets `Decode`.
#[proc_macro_derive(NewType, attributes(newtype))]
pub fn derive_new_type(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    newtype::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates `catalog()`, `TOOL_NAMES`, and `run()` on the MCP `Call` enum.
///
/// Each variant must carry:
/// - A doc comment (`/// ...`) used as the tool's MCP `description`
/// - `#[mcp(call = expr)]` for standard service calls wrapped in `value(&expr.await?)`, or
///   `#[mcp(raw = expr)]` for custom async dispatch expressions
///
/// Struct variants build an object schema from their fields (supporting `#[serde(flatten)]`,
/// `#[serde(default)]`, `Option<T>`, and `#[schema(...)]`). Use `#[serde(flatten)] form: T`
/// instead of tuple variants so all dispatch expressions bind field names explicitly.
#[proc_macro_derive(McpTools, attributes(mcp, schema))]
pub fn derive_mcp_tools(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    mcp_tools::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[cfg(test)]
mod tests {
    use super::{json_schema, mcp_tools, newtype, row_into};
    use syn::parse_quote;

    #[test]
    fn snake_case_converts_pascal_case() {
        assert_eq!(json_schema::to_snake_case("ProjectList"), "project_list");
        assert_eq!(json_schema::to_snake_case("CaptureRun"), "capture_run");
        assert_eq!(json_schema::to_snake_case("ScrollToEnd"), "scroll_to_end");
    }

    #[test]
    fn row_into_supports_nested_groups_and_extras() {
        let input = parse_quote! {
            #[row(try_into = DesignEntry, error = ApiError, nest(entry = NewDesignEntry), extra(stale = false))]
            struct Row {
                id: String,
                #[row(group = entry, parse)]
                kind: String,
                #[row(group = entry, rename = "evidence")]
                evidence_id: Option<String>,
            }
        };
        let out = row_into::expand(&input).unwrap().to_string();
        assert!(out.contains("TryFrom < Row > for DesignEntry"));
        assert!(out.contains("entry : NewDesignEntry"));
        assert!(out.contains("evidence : row . evidence_id"));
        assert!(out.contains("stale : false"));
    }

    #[test]
    fn row_into_rejects_parse_on_infallible_into() {
        let input = parse_quote! {
            #[row(into = Target)]
            struct Row {
                #[row(parse)]
                status: String,
            }
        };
        assert!(row_into::expand(&input).is_err());
    }

    #[test]
    fn mcp_tools_rejects_tuple_variants() {
        let input = parse_quote! {
            enum Call {
                /// Create a project
                #[mcp(call = projects::create(&state, &principal, form))]
                ProjectCreate(NewProject),
            }
        };
        assert!(mcp_tools::expand(&input).is_err());
    }

    #[test]
    fn mcp_tools_requires_doc_comment() {
        let input = parse_quote! {
            enum Call {
                #[mcp(call = projects::list(&state, &principal))]
                ProjectList {},
            }
        };
        assert!(mcp_tools::expand(&input).is_err());
    }

    fn expanded(input: &syn::DeriveInput) -> String {
        newtype::expand(input).unwrap().to_string()
    }

    #[test]
    fn new_type_plain_string_converts_infallibly() {
        let out = expanded(&parse_quote!(
            struct Id(String);
        ));
        assert!(out.contains("fn as_str"));
        assert!(out.contains("Infallible"));
        assert!(out.contains("Display for Id"));
        assert!(!out.contains("Deserialize"));
        assert!(out.contains("Encode"));
        assert!(out.contains("Decode"));
    }

    #[test]
    fn new_type_validated_only_converts_fallibly() {
        let out = expanded(&parse_quote!(
            #[newtype(validate = check)]
            struct Id(String);
        ));
        assert!(out.contains("fn parse"));
        assert!(out.contains("Deserialize < 'de > for Id"));
        assert!(
            !out.contains("Decode < 'r"),
            "a row must not skip validation"
        );
        assert!(!out.contains("convert :: From <"));
        assert!(!out.contains("Infallible"));
    }

    #[test]
    fn new_type_redacted_has_debug_and_no_display() {
        let out = expanded(&parse_quote!(
            #[newtype(redact)]
            struct Secret(String);
        ));
        assert!(out.contains("[redacted]"));
        assert!(!out.contains("Display"));
        assert!(!out.contains("Encode"));
    }

    #[test]
    fn new_type_redacted_binds_only_when_asked() {
        let out = expanded(&parse_quote!(
            #[newtype(redact, sql)]
            struct Digest(String);
        ));
        assert!(out.contains("Encode"));
    }

    #[test]
    fn new_type_numeric_wraps_integers() {
        let out = expanded(&parse_quote!(
            #[newtype(numeric)]
            struct Millis(i64);
        ));
        assert!(out.contains("fn get"));
        assert!(!out.contains("fn as_str"));
    }

    #[test]
    fn new_type_rejects_other_shapes() {
        let input = parse_quote!(
            struct Pair(String, String);
        );
        assert!(newtype::expand(&input).is_err());
    }

    #[test]
    fn json_schema_accepts_one_field_tuple_structs() {
        for input in [
            parse_quote!(
                struct Id(String);
            ),
            parse_quote!(
                struct Millis(i64);
            ),
        ] {
            assert!(json_schema::expand(&input).is_ok());
        }
    }
}
