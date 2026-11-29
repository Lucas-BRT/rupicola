//! Procedural macros for the Rupicola workspace.
//!
//! - [`RowInto`]: generates `From<Row>` / `TryFrom<Row>` conversions for SQLite row structs.
//! - [`JsonSchema`]: generates `rupicola_api::JsonSchema` implementations for API DTOs.
//! - [`McpTools`]: generates `Call::catalog()`, `Call::TOOL_NAMES`, and `Call::run()` from the
//!   `Call` enum so MCP tool schemas, descriptions, and dispatch stay in one place.

mod json_schema;
mod mcp_tools;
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
    use super::{json_schema, mcp_tools, row_into};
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
}
