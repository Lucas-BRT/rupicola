//! Problems: defects found in a project's interface.

use crate::ArtifactId;
use crate::CommentId;
use crate::Handle;
use crate::ProblemId;
use crate::ProjectId;
use crate::TimestampMs;
use serde::{Deserialize, Serialize};

text_enum! {
    /// Where a problem stands in triage.
    ProblemStatus {
        Open => "open",
        InProgress => "in-progress",
        Intentional => "intentional",
        FalsePositive => "false-positive",
        NeedsReprocess => "needs-reprocess",
        Resolved => "resolved",
    }
}

impl ProblemStatus {
    /// Human-readable label shown in the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::InProgress => "In progress",
            Self::Intentional => "Intentional",
            Self::FalsePositive => "False positive",
            Self::NeedsReprocess => "Needs reprocess",
            Self::Resolved => "Resolved",
        }
    }
}

text_enum! {
    Severity {
        Critical => "critical",
        Major => "major",
        Minor => "minor",
        Polish => "polish",
    }
}

impl Severity {
    /// Human-readable label shown in the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::Major => "Major",
            Self::Minor => "Minor",
            Self::Polish => "Polish",
        }
    }
}

text_enum! {
    /// How a problem was found.
    ProblemOrigin {
        AgentMeasured => "agent-measured",
        AgentVisual => "agent-visual",
        UserReported => "user-reported",
    }
}

impl ProblemOrigin {
    /// Human-readable label shown in the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AgentMeasured => "Agent · Measured",
            Self::AgentVisual => "Agent · Visual review",
            Self::UserReported => "User reported",
        }
    }
}

/// A design rule a problem violates.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Rule {
    pub scope: String,
    pub code: String,
    pub title: String,
}

/// `POST /v1/projects/{id}/problems`. `evidence` lists artifact ids of the same project.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct NewProblem {
    pub title: String,
    pub severity: Severity,
    pub origin: ProblemOrigin,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub viewport: String,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub diagnosis: String,
    #[serde(default)]
    pub proposed_solution: String,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Files that show the problem, by artifact id; they become one selection of proof.
    #[serde(default)]
    pub evidence: Vec<ArtifactId>,
    /// Selections that show the problem, made with it.
    #[serde(default)]
    pub selections: Vec<crate::NewSelection>,
}

/// `PATCH /v1/problems/{id}`: triage. Absent fields stay as they are.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ProblemPatch {
    #[serde(default)]
    pub status: Option<ProblemStatus>,
    #[serde(default)]
    pub severity: Option<Severity>,
    #[serde(default)]
    pub proposed_solution: Option<String>,
}

/// `POST /v1/problems/{id}/comments`
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct NewComment {
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Comment {
    pub id: CommentId,
    pub author: Option<Handle>,
    pub text: String,
    pub created_at: TimestampMs,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub id: ProblemId,
    pub project_id: ProjectId,
    pub title: String,
    pub status: ProblemStatus,
    pub severity: Severity,
    pub origin: ProblemOrigin,
    pub route: String,
    pub viewport: String,
    pub theme: String,
    pub diagnosis: String,
    pub proposed_solution: String,
    pub rules: Vec<Rule>,
    /// The artifact ids every selection holds up as proof, each once.
    pub evidence: Vec<ArtifactId>,
    /// The selections the problem cites.
    pub selections: Vec<crate::Selection>,
    pub comments: Vec<Comment>,
    pub author: Option<Handle>,
    pub created_at: TimestampMs,
    pub updated_at: TimestampMs,
}

/// One row of `GET /v1/projects/{id}/problems`, most recently updated first.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ProblemSummary {
    pub id: ProblemId,
    pub title: String,
    pub status: ProblemStatus,
    pub severity: Severity,
    pub origin: ProblemOrigin,
    pub route: String,
    pub updated_at: TimestampMs,
}
