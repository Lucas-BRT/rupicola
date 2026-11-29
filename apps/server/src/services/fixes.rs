//! Fixes that answer problems: filing with before/after proof, steps and review.

use crate::{
    domain::{
        ApiError, Principal,
        fix::{AFTER_LABEL, BEFORE_LABEL, check_step, validate, validate_review},
        job::compose_fix_trees,
        secret::now_ms,
    },
    repositories::{audit, fixes, jobs, scenarios, selections},
    services::{
        access::{require, require_publisher, require_reader},
        captures::require_project_artifact,
        selections::keep,
        settings,
    },
    state::AppState,
};
use rupicola_api::ArtifactId;
use rupicola_api::FixId;
use rupicola_api::ProblemId;
use rupicola_api::ProjectId;
use rupicola_api::{
    CapturePlanSpec, ComparisonView, Fix, FixSelectionLink, FixSelectionRole, FixStatus,
    FixSummary, NewFix, NewReview, NewSelection, NewStep, ProblemStatus, Role, SelectionItem,
    SelectionMark, Step, TokenKind,
};
use sqlx::SqliteConnection;
use std::collections::BTreeSet;

/// Project of a fix, checked against the caller's access.
async fn fix_access(
    state: &AppState,
    principal: &Principal,
    fix: &FixId,
    role: Role,
) -> Result<ProjectId, ApiError> {
    let project = fixes::project_of(&state.db, fix)
        .await?
        .ok_or(ApiError::NotFound)?;
    if role == Role::Reader {
        require_reader(state, principal, &project).await?;
    } else {
        require(state, principal, &project, role).await?;
    }
    Ok(project)
}

/// Fails unless the fix's problems and artifacts all belong to `project`; returns the
/// distinct problem ids.
async fn check_references<'a>(
    state: &AppState,
    project: &ProjectId,
    form: &'a NewFix,
) -> Result<BTreeSet<&'a ProblemId>, ApiError> {
    let problems: BTreeSet<&ProblemId> = form.problems.iter().collect();
    for problem in &problems {
        if !fixes::problem_belongs(&state.db, problem, project).await? {
            return Err(ApiError::invalid(
                "the problems must belong to this project",
            ));
        }
    }
    for comparison in &form.comparisons {
        for artifact in [
            Some(&comparison.before),
            Some(&comparison.after),
            comparison.diff.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            require_project_artifact(state, project, artifact).await?;
        }
    }
    for artifact in form.steps.iter().filter_map(|step| step.evidence.as_ref()) {
        require_project_artifact(state, project, artifact).await?;
    }
    Ok(problems)
}

/// An anchor of proof at an artifact the caller already checked belongs to the project.
async fn anchor(
    tx: &mut SqliteConnection,
    project: &ProjectId,
    artifact: &ArtifactId,
) -> Result<SelectionItem, ApiError> {
    let capture = fixes::capture_of_artifact(tx, project, artifact)
        .await?
        .ok_or(ApiError::invalid(
            "the comparisons must use files of this project",
        ))?;
    Ok(SelectionItem {
        capture,
        artifact: Some(artifact.to_owned()),
        path: None,
        mark: SelectionMark::Proof,
        fragment: None,
    })
}

/// The selections a new fix cites: its comparisons' before files as the baseline and their
/// after and diff files as proof, then any selections it brings.
async fn proofs(
    tx: &mut SqliteConnection,
    project: &ProjectId,
    form: &NewFix,
) -> Result<Vec<(FixSelectionRole, NewSelection)>, ApiError> {
    let mut before = Vec::new();
    let mut after = Vec::new();
    // Only the isolated comparisons are the fix's own proof; an integrated one also shows other
    // fixes' changes.
    for comparison in form
        .comparisons
        .iter()
        .filter(|comparison| comparison.view == ComparisonView::Isolated)
    {
        before.push(anchor(tx, project, &comparison.before).await?);
        after.push(anchor(tx, project, &comparison.after).await?);
        if let Some(diff) = &comparison.diff {
            after.push(anchor(tx, project, diff).await?);
        }
    }
    let mut all = Vec::new();
    for (role, label, items) in [
        (FixSelectionRole::Baseline, BEFORE_LABEL, before),
        (FixSelectionRole::SolutionProof, AFTER_LABEL, after),
    ] {
        if !items.is_empty() {
            all.push((
                role,
                NewSelection {
                    label: label.to_owned(),
                    items,
                },
            ));
        }
    }
    all.extend(
        form.baseline
            .iter()
            .cloned()
            .map(|s| (FixSelectionRole::Baseline, s)),
    );
    all.extend(
        form.proof
            .iter()
            .cloned()
            .map(|s| (FixSelectionRole::SolutionProof, s)),
    );
    Ok(all)
}

/// Verifies before/after capture plan parity and problem-baseline binding to prevent AI
/// proof hallucinations (e.g. comparing different routes, viewports, zoom levels, or themes).
async fn verify_comparison_parity(
    state: &AppState,
    principal: &Principal,
    project: &ProjectId,
    form: &NewFix,
    problems: &BTreeSet<&ProblemId>,
) -> Result<(), ApiError> {
    let has_override = form
        .mismatch_override_reason
        .as_deref()
        .is_some_and(|r| !r.trim().is_empty());
    if has_override {
        if principal.kind != TokenKind::Session
            && !settings::agent_mismatch_override_allowed(state, project).await?
        {
            return Err(ApiError::Forbidden);
        }
        return Ok(());
    }

    let isolated: Vec<_> = form
        .comparisons
        .iter()
        .filter(|c| c.view == ComparisonView::Isolated)
        .collect();
    if isolated.is_empty() {
        return Ok(());
    }

    let prob_ids: Vec<&str> = problems.iter().map(|problem| problem.as_str()).collect();
    let prob_evidence = fixes::problem_evidence_plans(&state.db, &prob_ids).await?;
    let prob_captures: BTreeSet<&str> = prob_evidence.iter().map(|(c, _)| c.as_str()).collect();
    let prob_digests: BTreeSet<&str> = prob_evidence
        .iter()
        .filter_map(|(_, d)| d.as_deref())
        .collect();

    for cmp in isolated {
        let before = fixes::artifact_plan_meta(&state.db, project, &cmp.before)
            .await?
            .ok_or_else(|| ApiError::invalid("before artifact not found in project"))?;
        let after = fixes::artifact_plan_meta(&state.db, project, &cmp.after)
            .await?
            .ok_or_else(|| ApiError::invalid("after artifact not found in project"))?;

        let (Some(b_json), Some(b_digest)) = (&before.plan_json, &before.plan_digest) else {
            return Err(ApiError::invalid(
                "before capture lacks a canonical plan_spec; recapture deterministically first",
            ));
        };
        let (Some(a_json), Some(a_digest)) = (&after.plan_json, &after.plan_digest) else {
            return Err(ApiError::invalid(
                "after capture lacks a canonical plan_spec; recapture deterministically first",
            ));
        };

        if b_digest != a_digest {
            let b_spec: CapturePlanSpec =
                serde_json::from_str(b_json).map_err(anyhow::Error::from)?;
            let a_spec: CapturePlanSpec =
                serde_json::from_str(a_json).map_err(anyhow::Error::from)?;
            let diffs: Vec<String> = b_spec
                .diff(&a_spec)
                .into_iter()
                .map(|m| format!("{}: {} != {}", m.field, m.before, m.after))
                .collect();
            return Err(ApiError::invalid(format!(
                "before/after capture plan mismatch ({}); re-run capture_recapture on the baseline capture or request a human mismatch_override_reason",
                diffs.join(", ")
            )));
        }

        if before.owner_id != after.owner_id {
            return Err(ApiError::invalid(format!(
                "before/after checkpoint mismatch: '{}' != '{}'",
                before.owner_id, after.owner_id
            )));
        }

        if !prob_evidence.is_empty()
            && !prob_captures.contains(before.capture_id.as_str())
            && !prob_digests.contains(b_digest.as_str())
        {
            return Err(ApiError::invalid(
                "fix baseline capture does not match any linked problem's evidence capture or plan_digest",
            ));
        }
    }
    Ok(())
}

/// Files a new fix in `project`, moving its problems to `in-progress` and citing its proofs.
pub async fn create(
    state: &AppState,
    principal: &Principal,
    project: &ProjectId,
    form: &NewFix,
) -> Result<Fix, ApiError> {
    require_publisher(state, principal, project, Role::Reviewer).await?;
    validate(form)?;
    let problems = check_references(state, project, form).await?;
    verify_comparison_parity(state, principal, project, form, &problems).await?;
    let id: FixId = uuid::Uuid::now_v7()
        .to_string()
        .try_into()
        .map_err(anyhow::Error::from)?;
    let now = now_ms();
    let mut tx = state.db.begin().await?;
    fixes::insert(
        &mut tx,
        &id,
        project,
        form,
        principal.handle.as_deref(),
        now,
    )
    .await?;
    for problem in &problems {
        fixes::link_problem(&mut tx, &id, problem).await?;
        fixes::set_problem_status(&mut tx, problem, ProblemStatus::InProgress, now).await?;
    }
    fixes::insert_details(&mut tx, &id, form, now).await?;
    for (position, (role, proof)) in proofs(&mut tx, project, form)
        .await?
        .into_iter()
        .enumerate()
    {
        let selection = keep(&mut tx, project, principal.handle.as_deref(), &proof).await?;
        let position = i64::try_from(position).map_err(anyhow::Error::from)?;
        fixes::cite(&mut tx, project, &id, selection.as_str(), role, position).await?;
    }
    audit::record(
        &mut *tx,
        Some(project.as_str()),
        principal.actor(),
        &format!("Filed fix {}", form.title.trim()),
    )
    .await?;
    tx.commit().await?;
    fixes::load(&state.db, &id).await
}

/// Lists every fix summary of `project`.
pub async fn list(
    state: &AppState,
    principal: &Principal,
    project: &ProjectId,
) -> Result<Vec<FixSummary>, ApiError> {
    require_reader(state, principal, project).await?;
    fixes::list(&state.db, project).await
}

/// Lists every fix of `project` in full.
pub async fn list_details(
    state: &AppState,
    principal: &Principal,
    project: &ProjectId,
) -> Result<Vec<Fix>, ApiError> {
    require_reader(state, principal, project).await?;
    fixes::list_details(&state.db, project).await
}

/// Loads one fix after checking the caller may read its project.
pub async fn get(state: &AppState, principal: &Principal, id: &FixId) -> Result<Fix, ApiError> {
    fix_access(state, principal, id, Role::Reader).await?;
    fixes::load(&state.db, id).await
}

/// Records one more verified step on `id`.
pub async fn add_step(
    state: &AppState,
    principal: &Principal,
    id: &FixId,
    step: NewStep,
) -> Result<Step, ApiError> {
    let project = fixes::project_of(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    require_publisher(state, principal, &project, Role::Reviewer).await?;
    check_step(&step)?;
    if let Some(artifact) = &step.evidence {
        require_project_artifact(state, &project, artifact).await?;
    }
    let now = now_ms();
    let mut tx = state.db.begin().await?;
    fixes::insert_step(&mut tx, id, &step, now).await?;
    fixes::touch(&mut tx, id, now).await?;
    tx.commit().await?;
    Ok(Step {
        step,
        created_at: now,
    })
}

/// Records a review of `id` and updates its linked problems accordingly.
pub async fn review(
    state: &AppState,
    principal: &Principal,
    id: &FixId,
    form: &NewReview,
) -> Result<Fix, ApiError> {
    let project = fix_access(state, principal, id, Role::Reviewer).await?;
    let problem_status = validate_review(form)?;
    let now = now_ms();
    let mut tx = state.db.begin().await?;
    let problems = fixes::apply_review(
        &mut tx,
        id,
        principal.handle.as_deref(),
        form.outcome,
        &form.comment,
        now,
    )
    .await?;
    if let Some(status) = problem_status {
        for problem in problems {
            fixes::set_problem_status(&mut tx, &problem, status, now).await?;
        }
    }
    audit::record(
        &mut *tx,
        Some(project.as_str()),
        principal.actor(),
        &format!("Reviewed fix {id}: {}", form.outcome),
    )
    .await?;
    tx.commit().await?;
    if form.outcome == FixStatus::Approved
        && settings::auto_recapture_enabled(state, &project).await?
    {
        enqueue_integrated_recaptures(state, principal, &project, id.as_str(), now).await?;
    }
    fixes::load(&state.db, id).await
}

async fn enqueue_integrated_recaptures(
    state: &AppState,
    principal: &Principal,
    project: &ProjectId,
    approved_fix_id: &str,
    now: i64,
) -> Result<(), ApiError> {
    let pending = fixes::pending_with_refs(&state.db, project, approved_fix_id).await?;
    if pending.is_empty() {
        return Ok(());
    }
    let approved = fixes::approved_with_refs(&state.db, project).await?;
    if approved.is_empty() {
        return Ok(());
    }
    let base_ref = settings::project_base_ref(state, project).await?;
    for (pending_id, pending_ref) in pending {
        let Some((scenario_name, scenario_hash)) =
            jobs::latest_scenario_for_fix(&state.db, &pending_id).await?
        else {
            continue;
        };
        let Some(version) =
            scenarios::version(&state.db, project, &scenario_name, &scenario_hash).await?
        else {
            continue;
        };
        let trees = compose_fix_trees(&base_ref, &pending_ref, &approved, false);
        if trees.is_empty() {
            continue;
        }
        jobs::cancel_open_for_fix(&state.db, &pending_id, now).await?;
        let cells = version.scenario.matrix.cells() * trees.len();
        let job_id = uuid::Uuid::now_v7().to_string();
        jobs::insert(
            &state.db,
            &jobs::NewRow {
                id: &job_id,
                project,
                scenario: &scenario_name,
                hash: &scenario_hash,
                fix: Some(&pending_id),
                trees: &trees,
                cells_total: u32::try_from(cells).map_err(anyhow::Error::from)?,
                created_by: principal.handle.as_deref(),
                now,
                plan_spec: None,
                parent_capture_id: None,
            },
        )
        .await?;
    }
    Ok(())
}

/// Makes `id` cite `selection` of the same project as `link.role`.
pub async fn cite_selection(
    state: &AppState,
    principal: &Principal,
    id: &FixId,
    selection: &str,
    link: &FixSelectionLink,
) -> Result<Fix, ApiError> {
    let project = fix_access(state, principal, id, Role::Reviewer).await?;
    if selections::project_of(&state.db, selection).await?.as_ref() != Some(&project) {
        return Err(ApiError::NotFound);
    }
    let mut tx = state.db.begin().await?;
    let next = fixes::next_selection_position(&mut tx, id).await?;
    fixes::cite(&mut tx, &project, id, selection, link.role, next).await?;
    tx.commit().await?;
    fixes::load(&state.db, id).await
}

/// Removes `selection` from `id`'s cited selections; the selection itself stays.
pub async fn uncite_selection(
    state: &AppState,
    principal: &Principal,
    id: &FixId,
    selection: &str,
) -> Result<Fix, ApiError> {
    fix_access(state, principal, id, Role::Reviewer).await?;
    fixes::uncite(&state.db, id, selection).await?;
    fixes::load(&state.db, id).await
}
