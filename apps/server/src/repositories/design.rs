//! The `design_entries` table.

use crate::domain::ApiError;
use rupicola_api::Handle;
use rupicola_api::ProjectId;
use rupicola_api::TimestampMs;
use rupicola_api::{DesignEntry, NewDesignEntry};
use sqlx::SqliteExecutor;

macro_rules! select_design {
    ($tail:literal) => {
        select_cols!(
            "id, kind, status, title, note, surface, supersedes, reference, evidence, author, created_at",
            concat!("FROM design_entries ", $tail)
        )
    };
}

/// A `design_entries` row.
#[derive(sqlx::FromRow, rupicola_macros::RowInto)]
#[row(try_into = DesignEntry, nest(entry = NewDesignEntry))]
struct Row {
    id: String,
    #[row(group = entry, parse)]
    kind: String,
    #[row(group = entry, parse)]
    status: String,
    #[row(group = entry)]
    title: String,
    #[row(group = entry)]
    note: String,
    #[row(group = entry)]
    surface: Option<String>,
    #[row(group = entry)]
    supersedes: Option<String>,
    #[row(group = entry)]
    reference: Option<String>,
    #[row(group = entry, opt_parse)]
    evidence: Option<String>,
    author: Option<Handle>,
    created_at: TimestampMs,
}

/// A project's records, newest first.
pub async fn list(
    db: impl SqliteExecutor<'_>,
    project: &ProjectId,
) -> Result<Vec<DesignEntry>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(select_design!(
        "WHERE project_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2"
    ))
    .bind(project)
    .bind(super::MAX_LIST_ITEMS)
    .fetch_all(db)
    .await?;
    rows.into_iter().map(DesignEntry::try_from).collect()
}

pub async fn get(db: impl SqliteExecutor<'_>, id: &str) -> Result<DesignEntry, ApiError> {
    let row: Row = sqlx::query_as(select_design!("WHERE id = ?1"))
        .bind(id)
        .fetch_one(db)
        .await?;
    row.try_into()
}

/// Whether `id` is a record of `project`.
pub async fn belongs(
    db: impl SqliteExecutor<'_>,
    id: &str,
    project: &ProjectId,
) -> sqlx::Result<bool> {
    let known: Option<String> =
        sqlx::query_scalar("SELECT id FROM design_entries WHERE id = ?1 AND project_id = ?2")
            .bind(id)
            .bind(project)
            .fetch_optional(db)
            .await?;
    Ok(known.is_some())
}

pub async fn insert(
    db: impl SqliteExecutor<'_>,
    id: &str,
    project: &ProjectId,
    form: &NewDesignEntry,
    author: Option<&Handle>,
    now: TimestampMs,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO design_entries (id, project_id, kind, status, title, note, surface,
           supersedes, reference, evidence, author, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )
    .bind(id)
    .bind(project)
    .bind(form.kind.as_str())
    .bind(form.status.as_str())
    .bind(form.title.trim())
    .bind(&form.note)
    .bind(&form.surface)
    .bind(&form.supersedes)
    .bind(&form.reference)
    .bind(&form.evidence)
    .bind(author)
    .bind(now)
    .execute(db)
    .await
    .map(drop)
}
