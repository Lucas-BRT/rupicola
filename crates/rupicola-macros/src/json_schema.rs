//! Implementation of `#[derive(JsonSchema)]`.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use std::collections::BTreeSet;
use syn::{
    Attribute, Data, DeriveInput, Expr, Fields, GenericArgument, Lit, LitStr, Meta, Path,
    PathArguments, Type,
};

pub fn doc_comment(attrs: &[Attribute]) -> Option<String> {
    let lines: Vec<String> = attrs
        .iter()
        .filter(|attr| attr.path().is_ident("doc"))
        .filter_map(|attr| {
            let Meta::NameValue(nv) = &attr.meta else {
                return None;
            };
            let Expr::Lit(expr_lit) = &nv.value else {
                return None;
            };
            let Lit::Str(s) = &expr_lit.lit else {
                return None;
            };
            Some(s.value().trim().to_owned())
        })
        .collect();
    let joined = lines.join(" ").trim().to_owned();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

pub fn is_option(ty: &Type) -> bool {
    let Type::Path(tp) = ty else {
        return false;
    };
    tp.path.segments.last().is_some_and(|seg| {
        seg.ident == "Option" && matches!(seg.arguments, PathArguments::AngleBracketed(_))
    })
}

pub fn unwrap_option(ty: &Type) -> &Type {
    if let Type::Path(tp) = ty
        && let Some(seg) = tp.path.segments.last()
        && seg.ident == "Option"
        && let PathArguments::AngleBracketed(args) = &seg.arguments
        && let Some(GenericArgument::Type(inner)) = args.args.first()
    {
        return inner;
    }
    ty
}

pub struct SerdeFieldOpts {
    pub rename: Option<String>,
    pub has_default: bool,
    pub flatten: bool,
    pub skip: bool,
}

pub fn parse_serde_field(attrs: &[Attribute]) -> syn::Result<SerdeFieldOpts> {
    let mut opts = SerdeFieldOpts {
        rename: None,
        has_default: false,
        flatten: false,
        skip: false,
    };
    for attr in attrs {
        if !attr.path().is_ident("serde") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                let lit: LitStr = meta.value()?.parse()?;
                opts.rename = Some(lit.value());
            } else if meta.path.is_ident("default") {
                if meta.input.peek(syn::Token![=]) {
                    let _: LitStr = meta.value()?.parse()?;
                }
                opts.has_default = true;
            } else if meta.path.is_ident("flatten") {
                opts.flatten = true;
            } else if meta.path.is_ident("skip") || meta.path.is_ident("skip_deserializing") {
                opts.skip = true;
            } else if meta.input.peek(syn::Token![=]) {
                let _: Expr = meta.value()?.parse()?;
            }
            Ok(())
        })?;
    }
    Ok(opts)
}

pub struct SchemaFieldOpts {
    pub with_fn: Option<Path>,
    pub min: Option<Expr>,
    pub max: Option<Expr>,
}

pub fn parse_schema_field(attrs: &[Attribute]) -> syn::Result<SchemaFieldOpts> {
    let mut opts = SchemaFieldOpts {
        with_fn: None,
        min: None,
        max: None,
    };
    for attr in attrs {
        if !attr.path().is_ident("schema") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("with") {
                opts.with_fn = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("min") {
                opts.min = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("max") {
                opts.max = Some(meta.value()?.parse()?);
            } else {
                return Err(meta.error("unknown #[schema(...)] attribute"));
            }
            Ok(())
        })?;
    }
    Ok(opts)
}

pub fn to_snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, ch) in name.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn field_schema_tokens(field: &syn::Field) -> syn::Result<TokenStream2> {
    let sopts = parse_schema_field(&field.attrs)?;
    let ty = unwrap_option(&field.ty);
    let mut base = if let Some(with_fn) = sopts.with_fn {
        quote!(#with_fn())
    } else {
        quote!(<#ty as ::rupicola_api::JsonSchema>::json_schema())
    };

    let doc = doc_comment(&field.attrs);
    let has_extra = sopts.min.is_some() || sopts.max.is_some() || doc.is_some();
    if has_extra {
        let min_stmt = sopts
            .min
            .map(|m| quote!(obj.insert("minimum".to_owned(), ::serde_json::json!(#m));));
        let max_stmt = sopts
            .max
            .map(|m| quote!(obj.insert("maximum".to_owned(), ::serde_json::json!(#m));));
        let doc_stmt = doc.map(|d| quote!(obj.entry("description".to_owned()).or_insert_with(|| ::serde_json::json!(#d));));
        base = quote!({
            let mut val = #base;
            if let Some(obj) = val.as_object_mut() {
                #min_stmt
                #max_stmt
                #doc_stmt
            }
            val
        });
    }
    Ok(base)
}

pub fn build_object_schema<'a>(
    fields: impl IntoIterator<Item = &'a syn::Field>,
    rename_all_snake: bool,
) -> syn::Result<TokenStream2> {
    let mut stmts = Vec::new();
    for field in fields {
        let serde_opts = parse_serde_field(&field.attrs)?;
        if serde_opts.skip {
            continue;
        }
        if serde_opts.flatten {
            let ty = &field.ty;
            stmts.push(quote! {
                ::rupicola_api::schema::merge_flattened(
                    &mut props,
                    &mut required,
                    &<#ty as ::rupicola_api::JsonSchema>::json_schema(),
                );
            });
            continue;
        }

        let ident = field
            .ident
            .as_ref()
            .ok_or_else(|| syn::Error::new_spanned(field, "expected named field"))?;
        let key = serde_opts.rename.unwrap_or_else(|| {
            let raw = ident.to_string();
            if rename_all_snake {
                to_snake_case(&raw)
            } else {
                raw
            }
        });
        let schema_expr = field_schema_tokens(field)?;
        stmts.push(quote!(props.insert(#key.to_owned(), #schema_expr);));

        if !is_option(&field.ty) && !serde_opts.has_default {
            stmts.push(quote! {
                let req_key = #key.to_owned();
                if !required.contains(&req_key) {
                    required.push(req_key);
                }
            });
        }
    }

    Ok(quote! {{
        let mut props = ::serde_json::Map::new();
        let mut required: ::std::vec::Vec<::std::string::String> = ::std::vec::Vec::new();
        #(#stmts)*
        ::serde_json::json!({
            "type": "object",
            "required": required,
            "properties": props,
        })
    }})
}

/// A one-field tuple struct is transparent: only the inner field's own docs and
/// `#[schema(...)]` apply, so wrapping a primitive never changes a published schema.
fn expand_struct(fields: &Fields) -> syn::Result<TokenStream2> {
    match fields {
        Fields::Named(named) => build_object_schema(&named.named, false),
        Fields::Unnamed(unnamed) if unnamed.unnamed.len() == 1 => {
            field_schema_tokens(&unnamed.unnamed[0])
        }
        _ => Err(syn::Error::new_spanned(
            fields,
            "JsonSchema only supports named-field structs and one-field tuple structs",
        )),
    }
}

fn expand_enum(input: &DeriveInput, data: &syn::DataEnum) -> syn::Result<TokenStream2> {
    let mut tag: Option<String> = None;
    let mut snake = false;
    for attr in &input.attrs {
        if !attr.path().is_ident("serde") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("tag") {
                let lit: LitStr = meta.value()?.parse()?;
                tag = Some(lit.value());
            } else if meta.path.is_ident("rename_all") {
                let lit: LitStr = meta.value()?.parse()?;
                if lit.value() == "snake_case" {
                    snake = true;
                }
            } else if meta.input.peek(syn::Token![=]) {
                let _: Expr = meta.value()?.parse()?;
            }
            Ok(())
        })?;
    }

    let Some(tag_name) = tag else {
        return Err(syn::Error::new_spanned(
            input,
            "JsonSchema for enums requires `#[serde(tag = \"...\")]`",
        ));
    };

    let mut variant_names = Vec::new();
    let mut prop_inserts = Vec::new();
    let mut seen_props = BTreeSet::new();

    for variant in &data.variants {
        let v_name = variant.ident.to_string();
        let wire_name = if snake {
            to_snake_case(&v_name)
        } else {
            v_name
        };
        variant_names.push(wire_name);

        if let Fields::Named(named) = &variant.fields {
            for field in &named.named {
                let serde_opts = parse_serde_field(&field.attrs)?;
                if serde_opts.skip {
                    continue;
                }
                let ident = field
                    .ident
                    .as_ref()
                    .ok_or_else(|| syn::Error::new_spanned(field, "expected named field"))?;
                let key = serde_opts.rename.unwrap_or_else(|| ident.to_string());
                if seen_props.insert(key.clone()) {
                    let schema_expr = field_schema_tokens(field)?;
                    prop_inserts.push(quote!(props.insert(#key.to_owned(), #schema_expr);));
                }
            }
        }
    }

    Ok(quote! {
        let mut props = ::serde_json::Map::new();
        props.insert(#tag_name.to_owned(), ::serde_json::json!({"enum": [#(#variant_names),*]}));
        #(#prop_inserts)*
        ::serde_json::json!({
            "type": "object",
            "required": [#tag_name],
            "properties": props,
        })
    })
}

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let body = match &input.data {
        Data::Struct(data) => expand_struct(&data.fields)?,
        Data::Enum(data) => expand_enum(input, data)?,
        Data::Union(_) => {
            return Err(syn::Error::new_spanned(
                input,
                "JsonSchema does not support unions",
            ));
        }
    };

    let ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics ::rupicola_api::JsonSchema for #ident #ty_generics #where_clause {
            fn json_schema() -> ::serde_json::Value {
                #body
            }
        }
    })
}
