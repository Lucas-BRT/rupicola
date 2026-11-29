//! Client for the Rupicola backend.
//!
//! Callers depend on the [`Api`] trait: [`HttpApi`] talks to a real backend and, with the
//! `mock` feature, `MockApi` lets a test script the answers without one.

use rupicola_api::CredentialId;
use rupicola_api::{ProjectId, Sha256Hex};
mod error;
mod http;
mod infra;
mod workspace;

use async_trait::async_trait;
use rupicola_api::{
    AuditEvent, Capture, CaptureCapabilities, CaptureDiff, CapturePage, CaptureRemoval,
    CaptureSummary, Citations, Comment, Credential, Credentials, DesignEntry, DocumentEdit,
    Finding, Fix, FixSelectionLink, FixSummary, IssuedCredential, IssuedInvite, Job, JobFailure,
    JobProgress, JobResult, LimitSettings, LimitValue, Limits, Lineage, LineageGraph, Me, Member,
    Missing, MissingQuery, NewComment, NewCredential, NewDesignEntry, NewFinding, NewFix,
    NewInvite, NewJob, NewProblem, NewProject, NewReview, NewSelection, NewStep, NewTopic,
    ParentsEdit, PasswordChange, PolicyView, Problem, ProblemPatch, ProblemSummary, Project,
    ProjectUpdate, RecaptureSettings, RecaptureSettingsPatch, Redeem, Register, Scenario,
    ScenarioSummary, ScenarioVersion, Selection, SessionToken, Setup, Step, SystemActionForm,
    SystemList, SystemVersion, Topic, TopicMove, TopicRename, TopicTree,
};

pub use error::{ClientError, Result};
pub use http::HttpApi;
pub use infra::{CredentialStore, McpTransport, StoredSession, upload_missing_blobs};
pub use workspace::WorkspaceClient;

/// The raw answer of the MCP endpoint. Any HTTP status is data here, because an MCP
/// client relays it instead of failing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpReply {
    pub status: u16,
    pub body: String,
}

/// A stored file as the backend serves it, which may be only the part a `Range` asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactBody {
    /// 200 for the whole file, 206 for the requested part.
    pub status: u16,
    pub content_type: Option<String>,
    /// Which bytes of the file `bytes` holds, for a 206.
    pub content_range: Option<String>,
    pub bytes: Vec<u8>,
}

/// What a client may ask of the backend. Every call that acts for a person takes the
/// bearer `token` returned by [`Api::sign_in`], [`Api::register`] or [`Api::setup`].
#[cfg_attr(feature = "mock", mockall::automock)]
#[async_trait]
pub trait Api: Send + Sync {
    /// Whether the first administrator still has to be created with [`Api::setup`].
    async fn setup_required(&self) -> Result<bool>;

    /// Creates the first administrator account and signs it in.
    async fn setup(&self, form: &Setup) -> Result<SessionToken>;

    async fn sign_in(&self, form: &Credentials) -> Result<SessionToken>;

    /// Creates an account with an invitation code and signs it in.
    async fn register(&self, form: &Register) -> Result<SessionToken>;

    async fn sign_out(&self, token: &str) -> Result<()>;

    /// Ends every other session of the person `token` belongs to.
    async fn sign_out_others(&self, token: &str) -> Result<()>;

    /// Changes the password of the person `token` belongs to; their other sessions end.
    ///
    /// # Errors
    ///
    /// [`ClientError::Invalid`] when the current password is wrong or the new one is not
    /// acceptable.
    async fn change_password(&self, token: &str, form: &PasswordChange) -> Result<()>;

    /// The sessions and machine tokens of the person `token` belongs to.
    async fn tokens(&self, token: &str) -> Result<Vec<Credential>>;

    /// Issues a machine token that acts as the person `token` belongs to. The secret is in
    /// the answer and is never shown again.
    ///
    /// # Errors
    ///
    /// [`ClientError::Forbidden`] when `token` is not a person's session.
    async fn create_token(&self, token: &str, form: &NewCredential) -> Result<IssuedCredential>;

    /// Revokes one of the caller's sessions or machine tokens by its id.
    async fn delete_token(&self, token: &str, id: &CredentialId) -> Result<()>;

    /// Who `token` belongs to.
    async fn me(&self, token: &str) -> Result<Me>;

    /// The projects the caller can see.
    async fn projects(&self, token: &str) -> Result<Vec<Project>>;

    async fn create_project(&self, token: &str, form: &NewProject) -> Result<Project>;

    /// Who belongs to `project`, and in which role.
    async fn members(&self, token: &str, project: &ProjectId) -> Result<Vec<Member>>;

    /// Removes `handle` from `project`.
    async fn remove_member(&self, token: &str, project: &ProjectId, handle: &str) -> Result<()>;

    /// The most recent access events of `project`.
    async fn audit(&self, token: &str, project: &ProjectId) -> Result<Vec<AuditEvent>>;

    /// Issues an invitation to `project`; the code is shown only in the answer.
    async fn create_invite(
        &self,
        token: &str,
        project: &ProjectId,
        form: &NewInvite,
    ) -> Result<IssuedInvite>;

    /// Joins the project an invitation code belongs to.
    async fn redeem_invite(&self, token: &str, form: &Redeem) -> Result<Project>;

    /// The captures of `project`, newest first.
    async fn captures(&self, token: &str, project: &ProjectId) -> Result<Vec<CaptureSummary>>;

    /// Searches captures of `project` with optional query parameters (such as `include=details`).
    async fn search_captures(
        &self,
        token: &str,
        project: &ProjectId,
        query: Option<String>,
    ) -> Result<CapturePage>;

    /// One capture, with its checkpoints, clips and findings.
    async fn capture(&self, token: &str, id: &str) -> Result<Capture>;

    /// Records an observation on a capture, optionally pointing at one of its artifacts.
    async fn add_finding(&self, token: &str, capture: &str, form: &NewFinding) -> Result<Finding>;

    /// Analyzes a capture's findings and opens deduplicated, unsuppressed problems on the server.
    async fn analyze_capture(
        &self,
        token: &str,
        project: &ProjectId,
        capture: &str,
    ) -> Result<Vec<Problem>>;

    /// The problems of `project`.
    async fn problems(&self, token: &str, project: &ProjectId) -> Result<Vec<ProblemSummary>>;

    /// Every problem of `project` with its rules, evidence and comments.
    async fn problems_detailed(&self, token: &str, project: &ProjectId) -> Result<Vec<Problem>>;

    /// One problem, with its evidence and comments.
    async fn problem(&self, token: &str, id: &str) -> Result<Problem>;

    /// Opens a problem on `project`.
    async fn create_problem(
        &self,
        token: &str,
        project: &ProjectId,
        form: &NewProblem,
    ) -> Result<Problem>;

    /// Changes the status, severity or proposed solution of a problem.
    async fn update_problem(&self, token: &str, id: &str, patch: &ProblemPatch) -> Result<Problem>;

    /// Adds a comment to a problem.
    async fn comment_problem(&self, token: &str, id: &str, form: &NewComment) -> Result<Comment>;

    /// The design records of `project`, newest first.
    async fn design(&self, token: &str, project: &ProjectId) -> Result<Vec<DesignEntry>>;

    /// Records a design brief, direction, tactic or decision on `project`.
    async fn add_design(
        &self,
        token: &str,
        project: &ProjectId,
        form: &NewDesignEntry,
    ) -> Result<DesignEntry>;

    /// The design-system versions of `project`, newest first, and which one is adopted.
    async fn design_systems(&self, token: &str, project: &ProjectId) -> Result<SystemList>;

    /// One version of the project's design system.
    async fn design_system(
        &self,
        token: &str,
        project: &ProjectId,
        id: &str,
    ) -> Result<SystemVersion>;

    /// A new draft, starting from the adopted version.
    async fn create_design_system(&self, token: &str, project: &ProjectId)
    -> Result<SystemVersion>;

    /// Replaces the document of a draft; `edit` names the generation it read.
    async fn edit_design_system(
        &self,
        token: &str,
        project: &ProjectId,
        id: &str,
        edit: &DocumentEdit,
    ) -> Result<SystemVersion>;

    /// Validates, reviews, adopts or varies a version.
    async fn act_on_design_system(
        &self,
        token: &str,
        project: &ProjectId,
        id: &str,
        form: &SystemActionForm,
    ) -> Result<SystemVersion>;

    /// The fixes of `project`.
    async fn fixes(&self, token: &str, project: &ProjectId) -> Result<Vec<FixSummary>>;

    /// Every fix of `project` with its comparisons, steps and reviews.
    async fn fixes_detailed(&self, token: &str, project: &ProjectId) -> Result<Vec<Fix>>;

    /// One fix, with its steps and reviews.
    async fn fix(&self, token: &str, id: &str) -> Result<Fix>;

    /// Records a fix for one or more problems of `project`.
    async fn create_fix(&self, token: &str, project: &ProjectId, form: &NewFix) -> Result<Fix>;

    /// The jobs of `project`, newest first; `open_only` keeps the ones waiting or running.
    async fn jobs(&self, token: &str, project: &ProjectId, open_only: bool) -> Result<Vec<Job>>;

    /// One job.
    async fn job(&self, token: &str, id: &str) -> Result<Job>;

    /// Queues a job to run a scenario of `project`.
    async fn create_job(&self, token: &str, project: &ProjectId, form: &NewJob) -> Result<Job>;

    /// Takes the oldest job the caller can run; none when there is nothing to do.
    async fn claim_job(&self, token: &str, project: &ProjectId) -> Result<Option<Job>>;

    /// Reports how far a held job is, which also keeps it held. A cancelled job comes back as
    /// such.
    async fn job_progress(&self, token: &str, id: &str, progress: &JobProgress) -> Result<Job>;

    /// Finishes a held job with the captures it made.
    async fn complete_job(&self, token: &str, id: &str, result: &JobResult) -> Result<Job>;

    /// Gives up on a held job.
    async fn fail_job(&self, token: &str, id: &str, failure: &JobFailure) -> Result<Job>;

    /// Cancels a job that has not finished.
    async fn cancel_job(&self, token: &str, id: &str) -> Result<Job>;

    /// Reads the project's capture settings (`auto_recapture`, `base_ref`).
    async fn capture_settings(&self, token: &str, project: &ProjectId)
    -> Result<RecaptureSettings>;

    /// Updates the project's capture settings (`auto_recapture`, `base_ref`).
    async fn update_capture_settings(
        &self,
        token: &str,
        project: &ProjectId,
        patch: &RecaptureSettingsPatch,
    ) -> Result<RecaptureSettings>;

    /// The latest version of each scenario of `project`.
    async fn scenarios(&self, token: &str, project: &ProjectId) -> Result<Vec<ScenarioSummary>>;

    /// The latest version of one scenario of `project`.
    async fn scenario(
        &self,
        token: &str,
        project: &ProjectId,
        name: &str,
    ) -> Result<ScenarioVersion>;

    /// A specific version of one scenario of `project`, by its content hash.
    async fn scenario_version(
        &self,
        token: &str,
        project: &ProjectId,
        name: &str,
        hash: &str,
    ) -> Result<ScenarioVersion>;

    /// Pushes a scenario definition; the same definition twice changes nothing.
    async fn push_scenario(
        &self,
        token: &str,
        project: &ProjectId,
        scenario: &Scenario,
    ) -> Result<ScenarioVersion>;

    /// Publishes an immutable capture record whose files were uploaded with
    /// [`Api::upload_project_blob`].
    async fn publish_record(
        &self,
        token: &str,
        project: &ProjectId,
        id: &str,
        record: &rupicola_api::record::CaptureRecord,
    ) -> Result<Capture>;

    /// Appends a step to a fix.
    async fn add_step(&self, token: &str, id: &str, form: &NewStep) -> Result<Step>;

    /// Reviews a fix; the backend moves its problems accordingly.
    async fn review_fix(&self, token: &str, id: &str, form: &NewReview) -> Result<Fix>;

    /// The bytes of an artifact; `range` is an HTTP `Range` header value. It is owned because
    /// the mock generated for this trait cannot take an optional borrowed argument.
    async fn artifact(&self, token: &str, id: &str, range: Option<String>) -> Result<ArtifactBody>;

    /// Queries which of `query.sha256` blobs are not yet stored for `project`.
    async fn missing_blobs(
        &self,
        token: &str,
        project: &ProjectId,
        query: &MissingQuery,
    ) -> Result<Missing>;

    /// Uploads a blob for `project` at its precomputed `sha256` digest, taking ownership of
    /// `data` to avoid copying it in memory.
    async fn upload_project_blob(
        &self,
        token: &str,
        project: &ProjectId,
        sha256: &Sha256Hex,
        data: Vec<u8>,
    ) -> Result<()>;

    /// Permanently deletes a problem from its project.
    async fn delete_problem(&self, token: &str, id: &str) -> Result<()>;

    async fn project(&self, token: &str, id: &str) -> Result<Project>;

    async fn update_project(&self, token: &str, id: &str, form: &ProjectUpdate) -> Result<Project>;

    async fn delete_project(&self, token: &str, id: &str) -> Result<()>;

    async fn project_limits(&self, token: &str, project: &ProjectId) -> Result<Limits>;

    async fn capture_capabilities(&self, token: &str) -> Result<CaptureCapabilities>;

    async fn capture_citations(&self, token: &str, id: &str) -> Result<Citations>;

    async fn delete_capture(&self, token: &str, id: &str, form: &CaptureRemoval) -> Result<()>;

    async fn recapture_capture(
        &self,
        token: &str,
        id: &str,
        form: &rupicola_api::RecaptureRequest,
    ) -> Result<Job>;

    async fn capture_lineage(
        &self,
        token: &str,
        id: &str,
        depth: Option<u32>,
    ) -> Result<LineageGraph>;

    async fn capture_parents(&self, token: &str, id: &str) -> Result<Lineage>;

    async fn edit_capture_parents(
        &self,
        token: &str,
        id: &str,
        form: &ParentsEdit,
    ) -> Result<Lineage>;

    async fn compare_captures(&self, token: &str, before: &str, after: &str)
    -> Result<CaptureDiff>;

    async fn cite_problem_selection(
        &self,
        token: &str,
        id: &str,
        selection: &str,
    ) -> Result<Problem>;

    async fn uncite_problem_selection(
        &self,
        token: &str,
        id: &str,
        selection: &str,
    ) -> Result<Problem>;

    async fn cite_fix_selection(
        &self,
        token: &str,
        id: &str,
        selection: &str,
        link: &FixSelectionLink,
    ) -> Result<Fix>;

    async fn uncite_fix_selection(&self, token: &str, id: &str, selection: &str) -> Result<Fix>;

    async fn create_selection(
        &self,
        token: &str,
        project: &ProjectId,
        form: &NewSelection,
    ) -> Result<Selection>;

    async fn selection(&self, token: &str, id: &str) -> Result<Selection>;

    async fn topic_tree(&self, token: &str, project: &ProjectId) -> Result<TopicTree>;

    async fn create_topic(
        &self,
        token: &str,
        project: &ProjectId,
        form: &NewTopic,
    ) -> Result<Topic>;

    async fn rename_topic(&self, token: &str, id: &str, form: &TopicRename) -> Result<Topic>;

    async fn move_topic(&self, token: &str, id: &str, form: &TopicMove) -> Result<Topic>;

    async fn delete_topic(&self, token: &str, id: &str, recursive: bool) -> Result<()>;

    async fn topic_captures(
        &self,
        token: &str,
        id: &str,
        direct: bool,
    ) -> Result<Vec<CaptureSummary>>;

    async fn file_topic_capture(&self, token: &str, id: &str, capture: &str) -> Result<()>;

    async fn unfile_topic_capture(&self, token: &str, id: &str, capture: &str) -> Result<()>;

    async fn list_devices(&self, token: &str, project: &ProjectId) -> Result<Vec<Credential>>;

    async fn create_device(
        &self,
        token: &str,
        project: &ProjectId,
        form: &NewCredential,
    ) -> Result<IssuedCredential>;

    async fn delete_device(
        &self,
        token: &str,
        project: &ProjectId,
        device: &CredentialId,
    ) -> Result<()>;

    async fn deletion_policy(&self, token: &str, project: &ProjectId) -> Result<PolicyView>;

    async fn set_deletion_policy(
        &self,
        token: &str,
        project: &ProjectId,
        form: &PolicyView,
    ) -> Result<PolicyView>;

    async fn project_settings(&self, token: &str, project: &ProjectId) -> Result<LimitSettings>;

    async fn set_project_setting(
        &self,
        token: &str,
        project: &ProjectId,
        key: &str,
        value: &LimitValue,
    ) -> Result<LimitSettings>;

    async fn reset_project_setting(
        &self,
        token: &str,
        project: &ProjectId,
        key: &str,
    ) -> Result<LimitSettings>;

    /// Sends one MCP JSON-RPC message.
    ///
    /// # Errors
    ///
    /// Only when the backend cannot be reached.
    async fn mcp(&self, token: &str, payload: &str) -> Result<McpReply>;
}
