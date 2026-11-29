//! SQLite queries for `problems`, `problem_rules`, `problem_selections` and `problem_comments`.

use crate::{domain::ApiError, repositories::selections};
use rupicola_api::ArtifactId;
use rupicola_api::CaptureId;
use rupicola_api::Handle;
use rupicola_api::ProblemId;
use rupicola_api::ProjectId;
use rupicola_api::SelectionId;
use rupicola_api::TimestampMs;
use rupicola_api::{
    Comment, NewProblem, Problem, ProblemPatch, ProblemStatus, ProblemSummary, Rule, Selection,
    Severity,
};
use sqlx::{SqliteConnection, SqlitePool};

/// A `problems` row as listed.
#[derive(sqlx::FromRow, rupicola_macros::RowInto)]
#[row(try_into = ProblemSummary)]
struct SummaryRow {
    #[row(try_from)]
    id: String,
    title: String,
    #[row(parse)]
    status: String,
    #[row(parse)]
    severity: String,
    #[row(parse)]
    origin: String,
    route: String,
    updated_at: TimestampMs,
}

/// A `problems` row; its rules, evidence and comments live in their own tables.
#[derive(sqlx::FromRow)]
struct ProblemRow {
    id: String,
    project_id: String,
    title: String,
    status: String,
    severity: String,
    origin: String,
    route: String,
    viewport: String,
    theme: String,
    diagnosis: String,
    proposed_solution: String,
    author: Option<Handle>,
    created_at: TimestampMs,
    updated_at: TimestampMs,
}

/// A `problem_rules` row.
#[derive(sqlx::FromRow, rupicola_macros::RowInto)]
#[row(into = Rule)]
struct RuleRow {
    scope: String,
    code: String,
    title: String,
}

/// A `problem_comments` row.
#[derive(sqlx::FromRow, rupicola_macros::RowInto)]
#[row(try_into = Comment)]
struct CommentRow {
    #[row(try_from)]
    id: String,
    author: Option<Handle>,
    text: String,
    created_at: TimestampMs,
}

impl ProblemRow {
    fn into_problem(
        self,
        rules: Vec<RuleRow>,
        evidence: Vec<ArtifactId>,
        selections: Vec<Selection>,
        comments: Vec<CommentRow>,
    ) -> Result<Problem, ApiError> {
        Ok(Problem {
            id: self.id.try_into().map_err(super::corrupt)?,
            project_id: self.project_id.try_into().map_err(super::corrupt)?,
            title: self.title,
            status: self.status.parse().map_err(anyhow::Error::from)?,
            severity: self.severity.parse().map_err(anyhow::Error::from)?,
            origin: self.origin.parse().map_err(anyhow::Error::from)?,
            route: self.route,
            viewport: self.viewport,
            theme: self.theme,
            diagnosis: self.diagnosis,
            proposed_solution: self.proposed_solution,
            rules: rules.into_iter().map(Rule::from).collect(),
            evidence,
            selections,
            comments: comments
                .into_iter()
                .map(Comment::try_from)
                .collect::<Result<Vec<_>, _>>()?,
            author: self.author,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

/// The project that owns `problem`, if it exists.
pub async fn project_of(
    db: &SqlitePool,
    problem: &ProblemId,
) -> Result<Option<ProjectId>, ApiError> {
    let project: Option<String> =
        sqlx::query_scalar("SELECT project_id FROM problems WHERE id = ?1")
            .bind(problem)
            .fetch_optional(db)
            .await?;
    super::stored(project)
}

/// The live capture that holds `artifact` in `project`, if any.
pub async fn resolve_evidence_capture(
    db: impl sqlx::SqliteExecutor<'_>,
    project: &ProjectId,
    artifact: &ArtifactId,
) -> Result<Option<CaptureId>, ApiError> {
    let capture: Option<String> = sqlx::query_scalar(
        "SELECT a.capture_id FROM artifacts a JOIN captures c ON c.id = a.capture_id
         WHERE a.id = ?1 AND c.project_id = ?2 AND c.deleted_at IS NULL",
    )
    .bind(artifact)
    .bind(project)
    .fetch_optional(db)
    .await?;
    crate::repositories::stored(capture)
}

/// Inserts a problem row with `status` and its rules inside `tx`.
pub async fn insert_with_status(
    tx: &mut SqliteConnection,
    id: &ProblemId,
    project: &ProjectId,
    form: &NewProblem,
    status: ProblemStatus,
    author: Option<&Handle>,
    now: TimestampMs,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO problems (id, project_id, title, status, severity, origin, route, viewport,
           theme, diagnosis, proposed_solution, author, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
    )
    .bind(id)
    .bind(project)
    .bind(form.title.trim())
    .bind(status.as_str())
    .bind(form.severity.as_str())
    .bind(form.origin.as_str())
    .bind(&form.route)
    .bind(&form.viewport)
    .bind(&form.theme)
    .bind(&form.diagnosis)
    .bind(&form.proposed_solution)
    .bind(author)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    for rule in &form.rules {
        sqlx::query(
            "INSERT OR IGNORE INTO problem_rules (problem_id, scope, code, title)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(id)
        .bind(&rule.scope)
        .bind(&rule.code)
        .bind(&rule.title)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Lists every problem summary of `project`, newest first.
pub async fn list(db: &SqlitePool, project: &ProjectId) -> Result<Vec<ProblemSummary>, ApiError> {
    let rows: Vec<SummaryRow> = sqlx::query_as(
        "SELECT id, title, status, severity, origin, route, updated_at
         FROM problems WHERE project_id = ?1 ORDER BY updated_at DESC, id DESC LIMIT ?2",
    )
    .bind(project)
    .bind(super::MAX_LIST_ITEMS)
    .fetch_all(db)
    .await?;
    rows.into_iter().map(ProblemSummary::try_from).collect()
}

#[derive(sqlx::FromRow)]
struct KeyedRuleRow {
    problem_id: String,
    #[sqlx(flatten)]
    row: RuleRow,
}

#[derive(sqlx::FromRow)]
struct KeyedSelectionRow {
    problem_id: String,
    #[sqlx(try_from = "String")]
    selection_id: SelectionId,
}

#[derive(sqlx::FromRow)]
struct KeyedCommentRow {
    problem_id: String,
    #[sqlx(flatten)]
    row: CommentRow,
}

/// Lists every problem of `project` in full, newest first, in bounded batch queries.
pub async fn list_details(db: &SqlitePool, project: &ProjectId) -> Result<Vec<Problem>, ApiError> {
    use std::collections::{HashMap, HashSet};
    let rows: Vec<ProblemRow> = sqlx::query_as(
        "SELECT id, project_id, title, status, severity, origin, route, viewport, theme, diagnosis,
           proposed_solution, author, created_at, updated_at
         FROM problems WHERE project_id = ?1 ORDER BY updated_at DESC, id DESC LIMIT ?2",
    )
    .bind(project)
    .bind(super::MAX_LIST_ITEMS)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();

    let mut qb = sqlx::QueryBuilder::new(
        "SELECT problem_id, scope, code, title FROM problem_rules WHERE problem_id",
    );
    super::push_in(&mut qb, &ids);
    qb.push(" ORDER BY problem_id, scope, code");
    let rule_rows: Vec<KeyedRuleRow> = qb.build_query_as().fetch_all(db).await?;
    let mut rules_by_id: HashMap<String, Vec<RuleRow>> = HashMap::new();
    for item in rule_rows {
        rules_by_id
            .entry(item.problem_id)
            .or_default()
            .push(item.row);
    }

    let mut qb = sqlx::QueryBuilder::new(
        "SELECT problem_id, selection_id FROM problem_selections WHERE problem_id",
    );
    super::push_in(&mut qb, &ids);
    qb.push(" ORDER BY problem_id, position");
    let sel_rows: Vec<KeyedSelectionRow> = qb.build_query_as().fetch_all(db).await?;
    let mut sel_ids_by_problem: HashMap<String, Vec<SelectionId>> = HashMap::new();
    let mut unique_sel_ids = HashSet::new();
    let mut all_sel_ids = Vec::new();
    for item in sel_rows {
        if unique_sel_ids.insert(item.selection_id.clone()) {
            all_sel_ids.push(item.selection_id.clone());
        }
        sel_ids_by_problem
            .entry(item.problem_id)
            .or_default()
            .push(item.selection_id);
    }
    let selections_by_id: HashMap<SelectionId, Selection> = if all_sel_ids.is_empty() {
        HashMap::new()
    } else {
        selections::load(db, &all_sel_ids)
            .await?
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect()
    };

    let mut qb = sqlx::QueryBuilder::new(
        "SELECT problem_id, id, author, text, created_at FROM problem_comments WHERE problem_id",
    );
    super::push_in(&mut qb, &ids);
    qb.push(" ORDER BY problem_id, created_at, id");
    let comment_rows: Vec<KeyedCommentRow> = qb.build_query_as().fetch_all(db).await?;
    let mut comments_by_id: HashMap<String, Vec<CommentRow>> = HashMap::new();
    for item in comment_rows {
        comments_by_id
            .entry(item.problem_id)
            .or_default()
            .push(item.row);
    }

    let mut detailed = Vec::with_capacity(rows.len());
    for row in rows {
        let rules = rules_by_id.remove(&row.id).unwrap_or_default();
        let comments = comments_by_id.remove(&row.id).unwrap_or_default();
        let cited = sel_ids_by_problem.remove(&row.id).unwrap_or_default();
        let problem_selections: Vec<Selection> = cited
            .into_iter()
            .filter_map(|sid| selections_by_id.get(&sid).cloned())
            .collect();
        let mut evidence: Vec<ArtifactId> = problem_selections
            .iter()
            .flat_map(Selection::proof)
            .cloned()
            .collect();
        evidence.sort();
        evidence.dedup();
        detailed.push(row.into_problem(rules, evidence, problem_selections, comments)?);
    }
    Ok(detailed)
}

/// Applies `patch` to `problem` inside `tx`.
pub async fn update(
    tx: &mut SqliteConnection,
    id: &ProblemId,
    patch: &ProblemPatch,
    now: TimestampMs,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE problems SET status = COALESCE(?2, status), severity = COALESCE(?3, severity),
           proposed_solution = COALESCE(?4, proposed_solution), updated_at = ?5
         WHERE id = ?1",
    )
    .bind(id)
    .bind(patch.status.map(ProblemStatus::as_str))
    .bind(patch.severity.map(Severity::as_str))
    .bind(&patch.proposed_solution)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Inserts a comment on `problem` inside `tx`.
pub async fn insert_comment(
    tx: &mut SqliteConnection,
    problem: &ProblemId,
    comment: &Comment,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO problem_comments (id, problem_id, author, text, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&comment.id)
    .bind(problem)
    .bind(&comment.author)
    .bind(&comment.text)
    .bind(comment.created_at)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Updates `problems.updated_at` inside `tx`.
pub async fn touch(
    tx: &mut SqliteConnection,
    problem: &ProblemId,
    now: TimestampMs,
) -> Result<(), ApiError> {
    sqlx::query("UPDATE problems SET updated_at = ?2 WHERE id = ?1")
        .bind(problem)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Makes `problem` cite `selection`, at `position` among its selections.
pub async fn cite(
    tx: &mut SqliteConnection,
    project: &ProjectId,
    problem: &ProblemId,
    selection: &str,
    position: usize,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT OR IGNORE INTO problem_selections (project_id, problem_id, selection_id, position)
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(project)
    .bind(problem)
    .bind(selection)
    .bind(i64::try_from(position).map_err(anyhow::Error::from)?)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Next selection position for `problem` inside `tx`.
pub async fn next_selection_position(
    tx: &mut SqliteConnection,
    problem: &ProblemId,
) -> Result<usize, ApiError> {
    let next: i64 = sqlx::query_scalar(
        "SELECT coalesce(max(position) + 1, 0) FROM problem_selections WHERE problem_id = ?1",
    )
    .bind(problem)
    .fetch_one(&mut *tx)
    .await?;
    Ok(usize::try_from(next).unwrap_or_default())
}

/// Removes `selection` from `problem`'s cited selections inside `tx`.
pub async fn uncite(
    tx: &mut SqliteConnection,
    problem: &ProblemId,
    selection: &str,
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM problem_selections WHERE problem_id = ?1 AND selection_id = ?2")
        .bind(problem)
        .bind(selection)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Permanently deletes a problem and its cascaded rows.
pub async fn delete(tx: &mut SqliteConnection, id: &ProblemId) -> Result<(), ApiError> {
    let result = sqlx::query("DELETE FROM problems WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

/// Loads one problem with its rules, selections, derived evidence and comments.
pub async fn load(db: &SqlitePool, id: &ProblemId) -> Result<Problem, ApiError> {
    let row: ProblemRow = sqlx::query_as(
        "SELECT id, project_id, title, status, severity, origin, route, viewport, theme, diagnosis,
           proposed_solution, author, created_at, updated_at
         FROM problems WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let rules: Vec<RuleRow> = sqlx::query_as(
        "SELECT scope, code, title FROM problem_rules WHERE problem_id = ?1 ORDER BY scope, code",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let cited: Vec<String> = sqlx::query_scalar(
        "SELECT selection_id FROM problem_selections WHERE problem_id = ?1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let cited = cited
        .into_iter()
        .map(SelectionId::try_from)
        .collect::<Result<Vec<_>, _>>()
        .map_err(super::corrupt)?;
    let selections = selections::load(db, &cited).await?;
    let mut evidence: Vec<ArtifactId> = selections
        .iter()
        .flat_map(Selection::proof)
        .cloned()
        .collect();
    evidence.sort();
    evidence.dedup();
    let comments: Vec<CommentRow> = sqlx::query_as(
        "SELECT id, author, text, created_at FROM problem_comments
         WHERE problem_id = ?1 ORDER BY created_at, id",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    row.into_problem(rules, evidence, selections, comments)
}
