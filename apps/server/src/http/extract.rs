//! Request extractors: the bearer token becomes the [`Principal`] behind it.

use crate::{
    domain::{ApiError, Principal},
    services,
    state::Shared,
};
use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use rupicola_api::SecretToken;

/// What precedes the secret in an `Authorization` header.
const BEARER_PREFIX: &str = "Bearer ";

impl FromRequestParts<Shared> for Principal {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> Result<Self, ApiError> {
        let secret = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix(BEARER_PREFIX))
            .ok_or(ApiError::Unauthorized)?;
        services::auth::principal(state, &SecretToken::from(secret)).await
    }
}

/// Parses one path segment; a value no resource can have is simply not found.
pub fn segment<T: std::str::FromStr>(raw: &str) -> Result<T, crate::domain::ApiError> {
    raw.parse().map_err(|_| crate::domain::ApiError::NotFound)
}
