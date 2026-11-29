//! Request extractors: the bearer token becomes the [`Principal`] behind it, and a body or
//! query string that cannot be read is answered like any other failure.

use crate::{
    domain::{ApiError, Principal},
    services,
    state::Shared,
};
use axum::{
    extract::{
        FromRequest, FromRequestParts,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header, request::Parts},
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

/// [`axum::Json`] whose rejection is an [`ApiError`].
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ApiError))]
pub struct ApiJson<T>(pub T);

/// [`axum::extract::Query`] whose rejection is an [`ApiError`].
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ApiError))]
pub struct ApiQuery<T>(pub T);

impl From<JsonRejection> for ApiError {
    /// Keeps the status axum would answer with; only the body changes.
    fn from(rejection: JsonRejection) -> Self {
        match &rejection {
            JsonRejection::JsonDataError(_) => Self::Invalid(rejection.body_text()),
            JsonRejection::MissingJsonContentType(_) => Self::UnsupportedMediaType,
            _ if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => Self::PayloadTooLarge,
            _ => Self::Malformed(rejection.body_text()),
        }
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::Malformed(rejection.body_text())
    }
}

/// Parses one path segment; a value no resource can have is simply not found.
pub fn segment<T: std::str::FromStr>(raw: &str) -> Result<T, crate::domain::ApiError> {
    raw.parse().map_err(|_| crate::domain::ApiError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, extract::FromRequest, http::Request, response::IntoResponse};
    use http_body_util::BodyExt as _;
    use rupicola_api::{ErrorBody, NewProject};

    async fn answer(error: crate::domain::ApiError) -> (u16, ErrorBody) {
        let response = error.into_response();
        let status = response.status().as_u16();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn rejected_body(content_type: Option<&str>, body: &'static str) -> (u16, ErrorBody) {
        let mut request = Request::post("/");
        if let Some(value) = content_type {
            request = request.header(header::CONTENT_TYPE, value);
        }
        let request = request.body(Body::from(body)).unwrap();
        match ApiJson::<NewProject>::from_request(request, &()).await {
            Ok(_) => panic!("the body was accepted"),
            Err(error) => answer(error).await,
        }
    }

    #[tokio::test]
    async fn a_bad_json_body_is_answered_with_an_error_body() {
        const JSON: Option<&str> = Some("application/json");
        let (status, body) = rejected_body(JSON, r#"{"id":"a/b","label":"x"}"#).await;
        assert_eq!((status, body.code.as_str()), (422, "invalid"));
        assert!(body.message.contains("project id"), "{}", body.message);

        let (status, body) = rejected_body(JSON, "{").await;
        assert_eq!((status, body.code.as_str()), (400, "malformed"));

        let (status, body) = rejected_body(None, "{}").await;
        assert_eq!(
            (status, body.code.as_str()),
            (415, "unsupported-media-type")
        );
    }

    #[tokio::test]
    async fn a_bad_query_string_is_answered_with_an_error_body() {
        #[derive(Debug, serde::Deserialize)]
        struct Depth {
            #[expect(dead_code, reason = "only its type matters")]
            depth: u32,
        }
        let (mut parts, ()) = Request::get("/?depth=far").body(()).unwrap().into_parts();
        let error = ApiQuery::<Depth>::from_request_parts(&mut parts, &())
            .await
            .map(|_| ())
            .unwrap_err();
        let (status, body) = answer(error).await;
        assert_eq!((status, body.code.as_str()), (400, "malformed"));
    }
}
