//! Implementation of `#[derive(NewType)]`.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Data, DeriveInput, Fields, Path, Type};

#[derive(Default)]
struct Opts {
    validate: Option<Path>,
    redact: bool,
    numeric: bool,
    sql: bool,
}

fn parse_opts(input: &DeriveInput) -> syn::Result<Opts> {
    let mut opts = Opts::default();
    for attr in &input.attrs {
        if !attr.path().is_ident("newtype") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("validate") {
                opts.validate = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("redact") {
                opts.redact = true;
            } else if meta.path.is_ident("sql") {
                opts.sql = true;
            } else if meta.path.is_ident("numeric") {
                opts.numeric = true;
            } else {
                return Err(meta.error("unknown #[newtype(...)] attribute"));
            }
            Ok(())
        })?;
    }
    if opts.numeric && (opts.redact || opts.validate.is_some()) {
        return Err(syn::Error::new_spanned(
            input,
            "`numeric` cannot be combined with `validate` or `redact`",
        ));
    }
    Ok(opts)
}

fn inner_type(input: &DeriveInput) -> syn::Result<&Type> {
    if let Data::Struct(data) = &input.data
        && let Fields::Unnamed(fields) = &data.fields
        && fields.unnamed.len() == 1
        && input.generics.params.is_empty()
    {
        return Ok(&fields.unnamed[0].ty);
    }
    Err(syn::Error::new_spanned(
        input,
        "NewType requires a non-generic tuple struct with exactly one field",
    ))
}

fn numeric(input: &DeriveInput, inner: &Type) -> TokenStream2 {
    let name = &input.ident;
    quote! {
        impl #name {
            #[must_use]
            pub const fn new(value: #inner) -> Self {
                Self(value)
            }

            #[must_use]
            pub const fn get(self) -> #inner {
                self.0
            }
        }

        impl ::std::convert::From<#inner> for #name {
            fn from(value: #inner) -> Self {
                Self(value)
            }
        }

        impl ::std::fmt::Display for #name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&self.0, f)
            }
        }

        impl ::std::str::FromStr for #name {
            type Err = ::std::num::ParseIntError;

            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                value.parse().map(Self)
            }
        }
    }
}

fn construction(input: &DeriveInput, validate: Option<&Path>) -> TokenStream2 {
    let name = &input.ident;
    let Some(validate) = validate else {
        return quote! {
            impl ::std::convert::From<::std::string::String> for #name {
                fn from(value: ::std::string::String) -> Self {
                    Self(value)
                }
            }

            impl ::std::convert::From<&str> for #name {
                fn from(value: &str) -> Self {
                    Self(value.to_owned())
                }
            }

            impl ::std::str::FromStr for #name {
                type Err = ::std::convert::Infallible;

                fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                    Ok(Self(value.to_owned()))
                }
            }
        };
    };
    quote! {
        impl #name {
            /// Validates `value` and wraps it.
            pub fn parse(
                value: impl ::std::convert::AsRef<str>,
            ) -> ::std::result::Result<Self, ::rupicola_api::InvalidValue> {
                let value = value.as_ref();
                #validate(value).map_err(::rupicola_api::InvalidValue)?;
                Ok(Self(value.to_owned()))
            }
        }

        impl ::std::convert::TryFrom<::std::string::String> for #name {
            type Error = ::rupicola_api::InvalidValue;

            fn try_from(
                value: ::std::string::String,
            ) -> ::std::result::Result<Self, Self::Error> {
                #validate(&value).map_err(::rupicola_api::InvalidValue)?;
                Ok(Self(value))
            }
        }

        impl ::std::convert::TryFrom<&str> for #name {
            type Error = ::rupicola_api::InvalidValue;

            fn try_from(value: &str) -> ::std::result::Result<Self, Self::Error> {
                Self::parse(value)
            }
        }

        impl ::std::str::FromStr for #name {
            type Err = ::rupicola_api::InvalidValue;

            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                Self::parse(value)
            }
        }

        impl<'de> ::serde::Deserialize<'de> for #name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                let value =
                    <::std::string::String as ::serde::Deserialize>::deserialize(deserializer)?;
                Self::try_from(value).map_err(::serde::de::Error::custom)
            }
        }
    }
}

/// Lets the wrapper be bound in a query and, when `decode` is set, read from a column.
/// Only a wrapper with no invariant and no secret gets `Decode`: the others are read as the
/// inner type and converted, so no row can skip validation.
fn sql(input: &DeriveInput, inner: &Type, decode: bool) -> TokenStream2 {
    let name = &input.ident;
    let decode = decode.then(|| {
        quote! {
            #[cfg(feature = "sqlx")]
            impl<'r> ::sqlx::Decode<'r, ::sqlx::Sqlite> for #name {
                fn decode(
                    value: ::sqlx::sqlite::SqliteValueRef<'r>,
                ) -> ::std::result::Result<Self, ::sqlx::error::BoxDynError> {
                    <#inner as ::sqlx::Decode<'r, ::sqlx::Sqlite>>::decode(value).map(Self)
                }
            }
        }
    });
    quote! {
        #decode

        #[cfg(feature = "sqlx")]
        impl ::sqlx::Type<::sqlx::Sqlite> for #name {
            fn type_info() -> ::sqlx::sqlite::SqliteTypeInfo {
                <#inner as ::sqlx::Type<::sqlx::Sqlite>>::type_info()
            }

            fn compatible(ty: &::sqlx::sqlite::SqliteTypeInfo) -> bool {
                <#inner as ::sqlx::Type<::sqlx::Sqlite>>::compatible(ty)
            }
        }

        #[cfg(feature = "sqlx")]
        impl<'q> ::sqlx::Encode<'q, ::sqlx::Sqlite> for #name {
            fn encode_by_ref(
                &self,
                buf: &mut <::sqlx::Sqlite as ::sqlx::Database>::ArgumentBuffer,
            ) -> ::std::result::Result<::sqlx::encode::IsNull, ::sqlx::error::BoxDynError> {
                <#inner as ::sqlx::Encode<'q, ::sqlx::Sqlite>>::encode_by_ref(&self.0, buf)
            }
        }
    }
}

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let opts = parse_opts(input)?;
    let inner = inner_type(input)?;
    // A secret must not reach a query by accident, so a redacted wrapper has to ask.
    let decode = !opts.redact && opts.validate.is_none();
    let sql = (!opts.redact || opts.sql).then(|| sql(input, inner, decode));
    if opts.numeric {
        let numeric = numeric(input, inner);
        return Ok(quote!(#numeric #sql));
    }
    let name = &input.ident;
    let construction = construction(input, opts.validate.as_ref());
    // A secret has no `Display`: reading it takes an explicit `as_str()`.
    let formatting = if opts.redact {
        let format = format!("{name}(\"[redacted]\")");
        quote! {
            impl ::std::fmt::Debug for #name {
                fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                    f.write_str(#format)
                }
            }
        }
    } else {
        quote! {
            impl ::std::fmt::Display for #name {
                fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                    ::std::fmt::Display::fmt(&self.0, f)
                }
            }
        }
    };
    Ok(quote! {
        impl #name {
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }

            #[must_use]
            pub fn into_inner(self) -> ::std::string::String {
                self.0
            }
        }

        impl ::std::convert::AsRef<str> for #name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl ::std::borrow::Borrow<str> for #name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }

        impl ::std::cmp::PartialEq<str> for #name {
            fn eq(&self, other: &str) -> bool {
                self.0 == other
            }
        }

        impl ::std::cmp::PartialEq<&str> for #name {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }

        #formatting
        #construction
        #sql
    })
}
