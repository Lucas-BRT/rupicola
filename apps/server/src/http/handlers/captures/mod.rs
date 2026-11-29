//! `/projects/{id}/captures`, `/captures/{id}`, `/artifacts/{id}` and project blob uploads.

use crate::{
    domain::{ApiError, Principal},
    services::{captures, uploads::Receiving},
    state::Shared,
};
use axum::{
    Json,
    body::Body,
    extract::{Path, Request, State},
    http::StatusCode,
    response::Response,
};
use rupicola_api::CaptureId;
use rupicola_api::ProjectId;
use rupicola_api::{
    Capture, CaptureCapabilities, CaptureSummary, Finding, Missing, MissingQuery, NewFinding,
};

/// 201 for a file stored now, 200 for one already kept.
const fn stored(created: bool) -> StatusCode {
    if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    }
}

/// `GET /v1/capture-capabilities`
pub async fn capabilities(_principal: Principal) -> Json<CaptureCapabilities> {
    Json(captures::capabilities().await)
}

/// `PUT /v1/projects/{id}/blobs/{sha256}`: the file arrives as a stream, cut when it takes
/// longer than the project allows in all or between two bytes.
pub async fn upload(
    State(state): State<Shared>,
    principal: Principal,
    Path((project, sha256)): Path<(String, String)>,
    mut body: Body,
) -> Result<StatusCode, ApiError> {
    use http_body_util::BodyExt as _;
    let project = crate::http::extract::segment(&project)?;
    let sha256 = crate::http::extract::segment(&sha256)?;
    let mut receiving = Receiving::begin(&state, &principal, &project, &sha256).await?;
    let deadline = tokio::time::Instant::now() + receiving.timeout();
    let idle = receiving.idle();
    loop {
        let wait = idle.min(deadline.saturating_duration_since(tokio::time::Instant::now()));
        let frame = match tokio::time::timeout(wait, body.frame()).await {
            Err(_) => return Err(ApiError::Timeout),
            Ok(None) => break,
            Ok(Some(frame)) => {
                frame.map_err(|e| ApiError::invalid(format!("the upload broke off: {e}")))?
            }
        };
        if let Ok(chunk) = frame.into_data() {
            receiving.take(&chunk).await?;
        }
    }
    receiving.finish(&state).await.map(stored)
}

handler!(
    /// `POST /v1/projects/{id}/blobs/missing`
    missing(project: ProjectId; query: MissingQuery) -> Missing => captures::missing
);

handler!(
    /// `GET /v1/projects/{id}/captures`
    list(project: ProjectId) -> Vec<CaptureSummary> => captures::list
);

handler!(
    /// `GET /v1/captures/{id}`
    get(id: CaptureId) -> Capture => captures::get
);

handler!(
    /// `POST /v1/captures/{id}/findings`
    created add_finding(id: CaptureId; form: NewFinding) -> Finding => move captures::add_finding
);

handler!(
    /// `POST /v1/captures/{id}/recapture`
    created recapture(id; form: rupicola_api::RecaptureRequest) -> rupicola_api::Job => crate::services::jobs::recapture_from_capture
);

/// `GET /v1/artifacts/{id}`: the file's bytes, for readers of its project.
pub async fn artifact(
    State(state): State<Shared>,
    principal: Principal,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    let id = crate::http::extract::segment(&id)?;
    let blob = captures::artifact(&state, &principal, &id).await?;
    crate::http::blob::respond(&state, blob.sha256, &blob.mime, request).await
}

#[cfg(test)]
mod tests;
