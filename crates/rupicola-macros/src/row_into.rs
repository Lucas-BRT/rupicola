//! Implementation of `#[derive(RowInto)]`.

use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, quote_spanned};
use std::collections::BTreeMap;
use syn::{
    Data, DeriveInput, Expr, Fields, Ident, LitStr, Path, Token, punctuated::Punctuated,
    spanned::Spanned,
};

struct StructOpts {
    target: Path,
    fallible: bool,
    error: Option<Path>,
    nested: BTreeMap<Ident, Path>,
    extras: Vec<(Ident, Expr)>,
}

#[derive(Clone, Copy)]
enum FieldConv {
    Move,
    Parse,
    OptParse,
    Json,
    TryFrom,
}

struct FieldOpts {
    rename: Option<Ident>,
    group: Option<Ident>,
    conv: FieldConv,
}

fn parse_struct_opts(input: &DeriveInput) -> syn::Result<StructOpts> {
    let mut into_target: Option<Path> = None;
    let mut try_into_target: Option<Path> = None;
    let mut error: Option<Path> = None;
    let mut nested = BTreeMap::new();
    let mut extras = Vec::new();

    for attr in &input.attrs {
        if !attr.path().is_ident("row") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("into") {
                into_target = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("try_into") {
                try_into_target = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("error") {
                error = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("nest") {
                let content;
                syn::parenthesized!(content in meta.input);
                let pairs =
                    Punctuated::<syn::MetaNameValue, Token![,]>::parse_terminated(&content)?;
                for pair in pairs {
                    let ident = pair
                        .path
                        .get_ident()
                        .ok_or_else(|| syn::Error::new_spanned(&pair.path, "expected field name"))?
                        .clone();
                    let Expr::Path(expr_path) = pair.value else {
                        return Err(syn::Error::new_spanned(
                            &pair.value,
                            "expected target struct path",
                        ));
                    };
                    nested.insert(ident, expr_path.path);
                }
            } else if meta.path.is_ident("extra") {
                let content;
                syn::parenthesized!(content in meta.input);
                let pairs =
                    Punctuated::<syn::MetaNameValue, Token![,]>::parse_terminated(&content)?;
                for pair in pairs {
                    let ident = pair
                        .path
                        .get_ident()
                        .ok_or_else(|| syn::Error::new_spanned(&pair.path, "expected field name"))?
                        .clone();
                    extras.push((ident, pair.value));
                }
            } else {
                return Err(meta.error("unknown #[row(...)] struct attribute"));
            }
            Ok(())
        })?;
    }

    match (into_target, try_into_target) {
        (Some(target), None) => Ok(StructOpts {
            target,
            fallible: false,
            error,
            nested,
            extras,
        }),
        (None, Some(target)) => Ok(StructOpts {
            target,
            fallible: true,
            error,
            nested,
            extras,
        }),
        (Some(_), Some(_)) => Err(syn::Error::new_spanned(
            input,
            "cannot specify both `into` and `try_into`",
        )),
        (None, None) => Err(syn::Error::new_spanned(
            input,
            "missing `#[row(into = ...)]` or `#[row(try_into = ...)]`",
        )),
    }
}

fn parse_field_opts(field: &syn::Field) -> syn::Result<FieldOpts> {
    let mut rename = None;
    let mut group = None;
    let mut conv = FieldConv::Move;

    for attr in &field.attrs {
        if !attr.path().is_ident("row") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                let value = meta.value()?;
                if value.peek(LitStr) {
                    let lit: LitStr = value.parse()?;
                    rename = Some(syn::parse_str::<Ident>(&lit.value())?);
                } else {
                    rename = Some(value.parse()?);
                }
            } else if meta.path.is_ident("group") {
                let value = meta.value()?;
                if value.peek(LitStr) {
                    let lit: LitStr = value.parse()?;
                    group = Some(syn::parse_str::<Ident>(&lit.value())?);
                } else {
                    group = Some(value.parse()?);
                }
            } else if meta.path.is_ident("parse") {
                conv = FieldConv::Parse;
            } else if meta.path.is_ident("opt_parse") {
                conv = FieldConv::OptParse;
            } else if meta.path.is_ident("json") {
                conv = FieldConv::Json;
            } else if meta.path.is_ident("try_from") {
                conv = FieldConv::TryFrom;
            } else {
                return Err(meta.error("unknown #[row(...)] field attribute"));
            }
            Ok(())
        })?;
    }

    Ok(FieldOpts {
        rename,
        group,
        conv,
    })
}

fn field_expr(
    field: &syn::Field,
    src: &Ident,
    conv: FieldConv,
    fallible: bool,
) -> syn::Result<TokenStream2> {
    let require_try = |attr: &str| {
        if fallible {
            Ok(())
        } else {
            Err(syn::Error::new_spanned(
                field,
                format!("`#[row({attr})]` requires `#[row(try_into = ...)]`"),
            ))
        }
    };
    let span = field.span();
    match conv {
        FieldConv::Move => Ok(quote_spanned!(span=> row.#src)),
        FieldConv::Parse => {
            require_try("parse")?;
            Ok(quote_spanned!(span=> row.#src.parse().map_err(::anyhow::Error::from)?))
        }
        FieldConv::OptParse => {
            require_try("opt_parse")?;
            Ok(quote_spanned!(
                span=> row.#src.as_deref().map(str::parse).transpose().map_err(::anyhow::Error::from)?
            ))
        }
        FieldConv::Json => {
            require_try("json")?;
            Ok(
                quote_spanned!(span=> ::serde_json::from_str(&row.#src).map_err(::anyhow::Error::from)?),
            )
        }
        FieldConv::TryFrom => {
            require_try("try_from")?;
            Ok(
                quote_spanned!(span=> ::std::convert::TryFrom::try_from(row.#src).map_err(::anyhow::Error::from)?),
            )
        }
    }
}

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let opts = parse_struct_opts(input)?;
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "RowInto only supports structs",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(
            input,
            "RowInto requires named fields",
        ));
    };

    let mut top_assignments = Vec::with_capacity(fields.named.len() + opts.extras.len());
    let mut grouped_assignments: BTreeMap<Ident, Vec<TokenStream2>> = BTreeMap::new();

    for field in &fields.named {
        let src = field
            .ident
            .as_ref()
            .ok_or_else(|| syn::Error::new_spanned(field, "expected named field"))?;
        let fopts = parse_field_opts(field)?;
        let dst = fopts.rename.as_ref().unwrap_or(src);
        let expr = field_expr(field, src, fopts.conv, opts.fallible)?;

        let assignment = quote!(#dst: #expr);
        if let Some(group) = fopts.group {
            if !opts.nested.contains_key(&group) {
                return Err(syn::Error::new_spanned(
                    field,
                    format!("group `{group}` is not declared in `#[row(nest({group} = ...))]`"),
                ));
            }
            grouped_assignments
                .entry(group)
                .or_default()
                .push(assignment);
        } else {
            top_assignments.push(assignment);
        }
    }

    for (group, group_ty) in &opts.nested {
        let fields = grouped_assignments.remove(group).unwrap_or_default();
        top_assignments.push(quote!(#group: #group_ty { #(#fields,)* }));
    }

    for (dst, expr) in &opts.extras {
        top_assignments.push(quote!(#dst: #expr));
    }

    let row_ident = &input.ident;
    let target = &opts.target;
    if opts.fallible {
        let err_ty = opts
            .error
            .unwrap_or_else(|| syn::parse_quote!(crate::domain::ApiError));
        Ok(quote! {
            impl ::std::convert::TryFrom<#row_ident> for #target {
                type Error = #err_ty;

                fn try_from(row: #row_ident) -> ::std::result::Result<Self, Self::Error> {
                    Ok(Self {
                        #(#top_assignments,)*
                    })
                }
            }
        })
    } else {
        Ok(quote! {
            impl ::std::convert::From<#row_ident> for #target {
                fn from(row: #row_ident) -> Self {
                    Self {
                        #(#top_assignments,)*
                    }
                }
            }
        })
    }
}
