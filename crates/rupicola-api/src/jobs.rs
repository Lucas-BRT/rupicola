//! Capture jobs: a request to run a scenario on trees of the code, taken by a runner.

use crate::CaptureId;
use crate::FixId;
use crate::Handle;
use crate::TimestampMs;
use serde::{Deserialize, Serialize};

text_enum! {
    /// Where a job stands.
    JobStatus {
        /// Waiting for a runner.
        Queued => "queued",
        /// A runner has it and reports how many captures it has made.
        Running => "running",
        /// Every capture was made and uploaded.
        Done => "done",
        /// The runner gave up; `error` says why.
        Failed => "failed",
        /// Someone cancelled it before it finished.
        Cancelled => "cancelled",
    }
}

impl JobStatus {
    /// Whether a runner still has something to do: the job is waiting or being worked on.
    #[must_use]
    pub const fn is_open(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

/// A tree of the code to capture: a git ref, with other refs merged on top.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct TreeSpec {
    /// Names the tree inside the job, such as `base` or `base+fix`.
    pub name: String,
    /// Git ref the runner checks out.
    pub base: String,
    /// Refs the runner merges on top, in order.
    #[serde(default)]
    pub merge: Vec<String>,
    /// Fixes those merges stand for, kept so a comparison knows what its trees had applied.
    #[serde(default)]
    pub fixes: Vec<FixId>,
}

/// `POST /v1/projects/{id}/jobs`
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct NewJob {
    /// Name of a scenario the project has.
    pub scenario: String,
    /// Exact version to run; the latest when absent.
    #[serde(default)]
    pub hash: Option<String>,
    /// The trees to capture, one set of captures each.
    pub trees: Vec<TreeSpec>,
    /// The fix this job's captures are for, when there is one.
    #[serde(default)]
    pub fix: Option<FixId>,
}

/// `POST /v1/captures/{id}/recapture`: queues a deterministic recapture job pinned to the
/// source capture's frozen [`crate::CapturePlanSpec`].
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct RecaptureRequest {
    /// Trees to capture; defaults to a single tree on the project's `base_ref` when empty.
    #[serde(default)]
    pub trees: Vec<TreeSpec>,
    /// Optional fix id associated with this recapture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<FixId>,
}

/// A capture a runner made for a job: which tree, viewport and theme it is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct JobCapture {
    /// A capture of the same project, already uploaded.
    pub capture: CaptureId,
    pub tree: String,
    pub viewport: String,
    #[serde(default)]
    pub theme: String,
}

/// A capture job.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Job {
    pub id: String,
    pub project_id: String,
    pub scenario: String,
    /// Version of the scenario the job runs.
    pub hash: String,
    pub fix: Option<FixId>,
    pub trees: Vec<TreeSpec>,
    pub status: JobStatus,
    /// Captures the whole job makes: the scenario's matrix times the trees.
    pub cells_total: u32,
    pub cells_done: u32,
    /// Who has the job.
    pub runner: Option<String>,
    pub error: Option<String>,
    pub captures: Vec<JobCapture>,
    pub created_by: Option<Handle>,
    pub created_at: TimestampMs,
    pub started_at: Option<TimestampMs>,
    pub finished_at: Option<TimestampMs>,
    /// Frozen plan spec when this job was created from `capture_recapture`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_spec: Option<crate::CapturePlanSpec>,
    /// Source capture id when this job was created from `capture_recapture`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_capture_id: Option<String>,
}

/// `POST /v1/jobs/{id}/progress`: how far the runner is. Also tells the server it is alive.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct JobProgress {
    pub cells_done: u32,
}

/// `POST /v1/jobs/{id}/complete`
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct JobResult {
    pub captures: Vec<JobCapture>,
}

/// `POST /v1/jobs/{id}/fail`
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct JobFailure {
    pub error: String,
}

/// Default base Git ref used when composing comparison trees.
pub const DEFAULT_BASE_REF: &str = "develop";
/// Default automatic recapture setting after a fix is approved.
pub const DEFAULT_AUTO_RECAPTURE: bool = true;
/// Default policy for whether non-human tokens (AI/machine) may pass `mismatch_override_reason`.
pub const DEFAULT_ALLOW_AGENT_MISMATCH_OVERRIDE: bool = false;

/// Project or server capture settings controlling automatic recapture, base branch, and parity override policy.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RecaptureSettings {
    pub auto_recapture: bool,
    pub base_ref: String,
    #[serde(default)]
    pub allow_agent_mismatch_override: bool,
}

/// `PATCH /v1/projects/{id}/capture-settings` or `PATCH /v1/settings/capture`
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct RecaptureSettingsPatch {
    #[serde(default)]
    pub auto_recapture: Option<bool>,
    #[serde(default)]
    pub base_ref: Option<String>,
    #[serde(default)]
    pub allow_agent_mismatch_override: Option<bool>,
}
