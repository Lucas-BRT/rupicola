//! `/me`, `/sessions` and `/setup`.

use crate::{
    domain::{ApiError, Principal},
    services::auth,
    state::Shared,
};
use axum::{Json, extract::State};
use rupicola_api::{Credentials, Me, PasswordChange, SessionToken, Setup, SetupStatus};

handler!(
    /// `POST /v1/sessions`
    anon created sign_in(; form: Credentials) -> SessionToken => move auth::sign_in
);

handler!(
    /// `DELETE /v1/sessions/current`
    no_content sign_out() => auth::sign_out
);

/// `GET /v1/me`
pub async fn me(principal: Principal) -> Json<Me> {
    Json(Me {
        kind: principal.kind,
        handle: principal.handle,
        admin: principal.admin,
        project: principal.project,
    })
}

handler!(
    /// `PUT /v1/me/password`
    no_content change_password(; form: PasswordChange) => move auth::change_password
);

handler!(
    /// `DELETE /v1/sessions/others`
    no_content sign_out_others() => auth::sign_out_others
);

/// `GET /v1/setup`
pub async fn setup_status(State(state): State<Shared>) -> Result<Json<SetupStatus>, ApiError> {
    Ok(Json(SetupStatus {
        required: auth::setup_required(&state).await?,
    }))
}

handler!(
    /// `POST /v1/setup`
    anon created setup(; form: Setup) -> SessionToken => move auth::setup
);
