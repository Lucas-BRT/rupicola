//! Selections: frozen lists of anchors into a project's captures, which problems and fixes
//! cite as proof. A selection is never changed; a new proof is a new selection.

use crate::{
    domain::{ApiError, Principal, secret::now_ms, selection},
    repositories::selections,
    services::access::{require_publisher, require_reader},
    state::AppState,
};
use rupicola_api::Handle;
use rupicola_api::ProjectId;
use rupicola_api::SelectionId;
use rupicola_api::{NewSelection, Role, Selection};
use sqlx::SqliteConnection;

/// Keeps `form` as a selection of `project` inside `tx`; returns its id. Every anchor must be a
/// live capture of the project, and a file one of that capture's.
///
/// # Errors
///
/// [`ApiError::Invalid`] naming the first anchor that is not.
pub async fn keep(
    tx: &mut SqliteConnection,
    project: &ProjectId,
    author: Option<&Handle>,
    form: &NewSelection,
) -> Result<SelectionId, ApiError> {
    let label = selection::validate(form)?;
    let id: SelectionId = uuid::Uuid::now_v7()
        .to_string()
        .try_into()
        .map_err(anyhow::Error::from)?;
    selections::insert(tx, id.as_str(), project, label, author, now_ms()).await?;
    for (position, item) in form.items.iter().enumerate() {
        let artifact = selections::resolve_item(tx, project, item).await?;
        let fragment = item
            .fragment
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(anyhow::Error::from)?;
        selections::insert_item(
            tx,
            selections::NewSelectionItem {
                project,
                selection_id: id.as_str(),
                position: i64::try_from(position).map_err(anyhow::Error::from)?,
                capture_id: item.capture.as_str(),
                artifact_id: artifact.as_deref(),
                mark: item.mark.as_str(),
                fragment: fragment.as_deref(),
            },
        )
        .await?;
    }
    Ok(id)
}

/// Keeps a new selection in `project` and returns it.
pub async fn create(
    state: &AppState,
    principal: &Principal,
    project: &ProjectId,
    form: &NewSelection,
) -> Result<Selection, ApiError> {
    require_publisher(state, principal, project, Role::Reviewer).await?;
    let mut tx = state.db.begin().await?;
    let id = keep(&mut tx, project, principal.handle.as_ref(), form).await?;
    tx.commit().await?;
    let kept = selections::load(&state.db, std::slice::from_ref(&id)).await?;
    kept.into_iter().next().ok_or(ApiError::NotFound)
}

/// Loads one selection after checking the caller may read its project.
pub async fn get(
    state: &AppState,
    principal: &Principal,
    id: &SelectionId,
) -> Result<Selection, ApiError> {
    let project = selections::project_of(&state.db, id.as_str())
        .await?
        .ok_or(ApiError::NotFound)?;
    require_reader(state, principal, &project).await?;
    let kept = selections::load(&state.db, std::slice::from_ref(&id.to_owned())).await?;
    kept.into_iter().next().ok_or(ApiError::NotFound)
}
