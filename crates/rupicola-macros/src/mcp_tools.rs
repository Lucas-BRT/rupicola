//! Implementation of `#[derive(McpTools)]`.

use crate::json_schema::{build_object_schema, doc_comment, to_snake_case};
use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, quote_spanned};
use syn::{Data, DeriveInput, Expr, Fields, Variant, spanned::Spanned};

enum DispatchKind {
    Call(Expr),
    Raw(Expr),
}

fn parse_mcp_attr(variant: &Variant) -> syn::Result<DispatchKind> {
    let mut call_expr: Option<Expr> = None;
    let mut raw_expr: Option<Expr> = None;

    for attr in &variant.attrs {
        if !attr.path().is_ident("mcp") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("call") {
                call_expr = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("raw") {
                raw_expr = Some(meta.value()?.parse()?);
            } else {
                return Err(meta.error("unknown #[mcp(...)] attribute; expected `call` or `raw`"));
            }
            Ok(())
        })?;
    }

    match (call_expr, raw_expr) {
        (Some(expr), None) => Ok(DispatchKind::Call(expr)),
        (None, Some(expr)) => Ok(DispatchKind::Raw(expr)),
        (Some(_), Some(_)) => Err(syn::Error::new_spanned(
            variant,
            "cannot specify both `#[mcp(call = ...)]` and `#[mcp(raw = ...)]`",
        )),
        (None, None) => Err(syn::Error::new_spanned(
            variant,
            "missing `#[mcp(call = ...)]` or `#[mcp(raw = ...)]`",
        )),
    }
}

fn variant_schema(variant: &Variant) -> syn::Result<TokenStream2> {
    match &variant.fields {
        Fields::Unit => Ok(quote!(
            ::serde_json::json!({"type": "object", "required": [], "properties": {}})
        )),
        Fields::Unnamed(_) => Err(syn::Error::new_spanned(
            variant,
            "McpTools only supports struct or unit variants; use `{ #[serde(flatten)] form: T }`",
        )),
        Fields::Named(named) => build_object_schema(&named.named, false),
    }
}

fn variant_pattern(variant: &Variant) -> syn::Result<TokenStream2> {
    let ident = &variant.ident;
    match &variant.fields {
        Fields::Unit => Ok(quote!(Self::#ident)),
        Fields::Unnamed(_) => Err(syn::Error::new_spanned(
            variant,
            "McpTools only supports struct or unit variants",
        )),
        Fields::Named(named) => {
            let field_idents = named
                .named
                .iter()
                .map(|f| {
                    f.ident
                        .as_ref()
                        .ok_or_else(|| syn::Error::new_spanned(f, "expected named field"))
                })
                .collect::<syn::Result<Vec<_>>>()?;
            Ok(quote!(Self::#ident { #(#field_idents),* }))
        }
    }
}

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "McpTools only supports enums",
        ));
    };

    let mut tool_entries = Vec::with_capacity(data.variants.len());
    let mut tool_names = Vec::with_capacity(data.variants.len());
    let mut run_arms = Vec::with_capacity(data.variants.len());

    for variant in &data.variants {
        let name = to_snake_case(&variant.ident.to_string());
        let description = doc_comment(&variant.attrs).ok_or_else(|| {
            syn::Error::new_spanned(variant, "McpTools variant requires a doc comment")
        })?;
        let schema = variant_schema(variant)?;
        let pattern = variant_pattern(variant)?;
        let dispatch = match parse_mcp_attr(variant)? {
            DispatchKind::Call(expr) => quote_spanned!(expr.span()=> value(&#expr.await?)),
            DispatchKind::Raw(expr) => quote_spanned!(expr.span()=> #expr),
        };

        tool_names.push(name.clone());
        tool_entries.push(quote! {{
            let schema = #schema;
            ::serde_json::json!({
                "name": #name,
                "description": #description,
                "inputSchema": schema,
            })
        }});
        run_arms.push(quote!(#pattern => #dispatch,));
    }

    let ident = &input.ident;
    Ok(quote! {
        impl #ident {
            /// Every tool's name, in declaration order.
            pub const TOOL_NAMES: &'static [&'static str] = &[#(#tool_names),*];

            /// What `tools/list` returns.
            pub fn catalog() -> ::std::vec::Vec<::serde_json::Value> {
                ::std::vec![#(#tool_entries),*]
            }

            async fn run(
                self,
                state: crate::state::Shared,
                principal: crate::domain::Principal,
            ) -> ::std::result::Result<::serde_json::Value, crate::domain::ApiError> {
                match self {
                    #(#run_arms)*
                }
            }
        }
    })
}
