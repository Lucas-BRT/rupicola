//! `/projects/{id}/jobs` and `/jobs/{id}` handlers.

use crate::http::extract::ApiQuery;
use crate::{
    domain::{ApiError, Principal},
    services::jobs,
    state::Shared,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rupicola_api::{Job, JobFailure, JobProgress, JobResult, NewJob, ProjectId};
use serde::Deserialize;

/// `GET /v1/projects/{id}/jobs?open=true`
#[derive(Deserialize)]
pub struct ListQuery {
    /// Only the jobs still waiting or running.
    #[serde(default)]
    open: bool,
}

handler!(
    /// `POST /v1/projects/{id}/jobs`
    created create(project: ProjectId; form: NewJob) -> Job => jobs::create
);

/// `GET /v1/projects/{id}/jobs`
pub async fn list(
    State(state): State<Shared>,
    principal: Principal,
    Path(project): Path<String>,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<Vec<Job>>, ApiError> {
    let project = crate::http::extract::segment(&project)?;
    jobs::list(&state, &principal, &project, query.open)
        .await
        .map(Json)
}

/// `POST /v1/projects/{id}/jobs/claim`: 200 with the job the caller now holds, or 204 when
/// there is nothing to do.
pub async fn claim(
    State(state): State<Shared>,
    principal: Principal,
    Path(project): Path<String>,
) -> Result<Response, ApiError> {
    let project = crate::http::extract::segment(&project)?;
    Ok(match jobs::claim(&state, &principal, &project).await? {
        Some(job) => Json(job).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    })
}

handler!(
    /// `GET /v1/jobs/{id}`
    get(id) -> Job => jobs::get
);

handler!(
    /// `POST /v1/jobs/{id}/progress`
    progress(id; progress: JobProgress) -> Job => move jobs::progress
);

handler!(
    /// `POST /v1/jobs/{id}/complete`
    complete(id; result: JobResult) -> Job => jobs::complete
);

handler!(
    /// `POST /v1/jobs/{id}/fail`
    fail(id; failure: JobFailure) -> Job => jobs::fail
);

handler!(
    /// `POST /v1/jobs/{id}/cancel`
    cancel(id) -> Job => jobs::cancel
);

#[cfg(test)]
mod tests;
