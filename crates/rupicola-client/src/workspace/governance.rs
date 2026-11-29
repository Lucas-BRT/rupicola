use super::WorkspaceClient;
use crate::{Api, Result};
use async_trait::async_trait;
use rupicola_api::CaptureId;
use rupicola_api::FixId;
use rupicola_api::ProblemId;
use rupicola_api::ProjectId;
use rupicola_api::SelectionId;
use rupicola_api::{
    CaptureSummary, Comment, DesignEntry, DesignLogOps, DesignSystemReadOps, DesignSystemWriteOps,
    DocumentEdit, Fix, FixReadOps, FixSelectionLink, FixSelectionOps, FixSummary, FixWriteOps,
    NewComment, NewDesignEntry, NewFix, NewProblem, NewReview, NewSelection, NewStep, NewTopic,
    Problem, ProblemPatch, ProblemReadOps, ProblemSelectionOps, ProblemSummary, ProblemWriteOps,
    Selection, SelectionOps, Step, SystemActionForm, SystemList, SystemVersion, Topic, TopicMove,
    TopicReadOps, TopicRename, TopicTree, TopicWriteOps,
};

#[async_trait]
impl<A: Api> ProblemReadOps for WorkspaceClient<A> {
    async fn problem_list(&self, project: &ProjectId) -> Result<Vec<ProblemSummary>> {
        self.api.problems(&self.token, project).await
    }

    async fn problem_list_detailed(&self, project: &ProjectId) -> Result<Vec<Problem>> {
        self.api.problems_detailed(&self.token, project).await
    }

    async fn problem_get(&self, id: &ProblemId) -> Result<Problem> {
        self.api.problem(&self.token, id.as_str()).await
    }
}

#[async_trait]
impl<A: Api> ProblemWriteOps for WorkspaceClient<A> {
    async fn problem_create(&self, project: &ProjectId, form: &NewProblem) -> Result<Problem> {
        self.api.create_problem(&self.token, project, form).await
    }

    async fn problem_delete(&self, id: &ProblemId) -> Result<()> {
        self.api.delete_problem(&self.token, id.as_str()).await
    }

    async fn problem_triage(&self, id: &ProblemId, patch: &ProblemPatch) -> Result<Problem> {
        self.api
            .update_problem(&self.token, id.as_str(), patch)
            .await
    }

    async fn problem_comment(&self, id: &ProblemId, form: &NewComment) -> Result<Comment> {
        self.api
            .comment_problem(&self.token, id.as_str(), form)
            .await
    }

    async fn problem_analyze(
        &self,
        project: &ProjectId,
        capture: &CaptureId,
    ) -> Result<Vec<Problem>> {
        self.api
            .analyze_capture(&self.token, project, capture.as_str())
            .await
    }
}

#[async_trait]
impl<A: Api> ProblemSelectionOps for WorkspaceClient<A> {
    async fn problem_cite_selection(
        &self,
        id: &ProblemId,
        selection: &SelectionId,
    ) -> Result<Problem> {
        self.api
            .cite_problem_selection(&self.token, id.as_str(), selection.as_str())
            .await
    }

    async fn problem_uncite_selection(
        &self,
        id: &ProblemId,
        selection: &SelectionId,
    ) -> Result<Problem> {
        self.api
            .uncite_problem_selection(&self.token, id.as_str(), selection.as_str())
            .await
    }
}

#[async_trait]
impl<A: Api> FixReadOps for WorkspaceClient<A> {
    async fn fix_list(&self, project: &ProjectId) -> Result<Vec<FixSummary>> {
        self.api.fixes(&self.token, project).await
    }

    async fn fix_list_detailed(&self, project: &ProjectId) -> Result<Vec<Fix>> {
        self.api.fixes_detailed(&self.token, project).await
    }

    async fn fix_get(&self, id: &FixId) -> Result<Fix> {
        self.api.fix(&self.token, id.as_str()).await
    }
}

#[async_trait]
impl<A: Api> FixWriteOps for WorkspaceClient<A> {
    async fn fix_create(&self, project: &ProjectId, form: &NewFix) -> Result<Fix> {
        self.api.create_fix(&self.token, project, form).await
    }

    async fn fix_step(&self, id: &FixId, form: &NewStep) -> Result<Step> {
        self.api.add_step(&self.token, id.as_str(), form).await
    }

    async fn fix_review(&self, id: &FixId, form: &NewReview) -> Result<Fix> {
        self.api.review_fix(&self.token, id.as_str(), form).await
    }
}

#[async_trait]
impl<A: Api> FixSelectionOps for WorkspaceClient<A> {
    async fn fix_cite_selection(
        &self,
        id: &FixId,
        selection: &SelectionId,
        link: &FixSelectionLink,
    ) -> Result<Fix> {
        self.api
            .cite_fix_selection(&self.token, id.as_str(), selection.as_str(), link)
            .await
    }

    async fn fix_uncite_selection(&self, id: &FixId, selection: &SelectionId) -> Result<Fix> {
        self.api
            .uncite_fix_selection(&self.token, id.as_str(), selection.as_str())
            .await
    }
}

#[async_trait]
impl<A: Api> SelectionOps for WorkspaceClient<A> {
    async fn selection_create(
        &self,
        project: &ProjectId,
        form: &NewSelection,
    ) -> Result<Selection> {
        self.api.create_selection(&self.token, project, form).await
    }

    async fn selection_get(&self, id: &SelectionId) -> Result<Selection> {
        self.api.selection(&self.token, id.as_str()).await
    }
}

#[async_trait]
impl<A: Api> DesignLogOps for WorkspaceClient<A> {
    async fn design_list(&self, project: &ProjectId) -> Result<Vec<DesignEntry>> {
        self.api.design(&self.token, project).await
    }

    async fn design_record(
        &self,
        project: &ProjectId,
        form: &NewDesignEntry,
    ) -> Result<DesignEntry> {
        self.api.add_design(&self.token, project, form).await
    }
}

#[async_trait]
impl<A: Api> DesignSystemReadOps for WorkspaceClient<A> {
    async fn design_system_list(&self, project: &ProjectId) -> Result<SystemList> {
        self.api.design_systems(&self.token, project).await
    }

    async fn design_system_get(&self, project: &ProjectId, version: &str) -> Result<SystemVersion> {
        self.api.design_system(&self.token, project, version).await
    }
}

#[async_trait]
impl<A: Api> DesignSystemWriteOps for WorkspaceClient<A> {
    async fn design_system_create(&self, project: &ProjectId) -> Result<SystemVersion> {
        self.api.create_design_system(&self.token, project).await
    }

    async fn design_system_edit(
        &self,
        project: &ProjectId,
        version: &str,
        edit: &DocumentEdit,
    ) -> Result<SystemVersion> {
        self.api
            .edit_design_system(&self.token, project, version, edit)
            .await
    }

    async fn design_system_act(
        &self,
        project: &ProjectId,
        version: &str,
        form: &SystemActionForm,
    ) -> Result<SystemVersion> {
        self.api
            .act_on_design_system(&self.token, project, version, form)
            .await
    }
}

#[async_trait]
impl<A: Api> TopicReadOps for WorkspaceClient<A> {
    async fn topic_tree(&self, project: &ProjectId) -> Result<TopicTree> {
        self.api.topic_tree(&self.token, project).await
    }

    async fn topic_captures(&self, id: &str, direct: bool) -> Result<Vec<CaptureSummary>> {
        self.api.topic_captures(&self.token, id, direct).await
    }
}

#[async_trait]
impl<A: Api> TopicWriteOps for WorkspaceClient<A> {
    async fn topic_create(&self, project: &ProjectId, form: &NewTopic) -> Result<Topic> {
        self.api.create_topic(&self.token, project, form).await
    }

    async fn topic_rename(&self, id: &str, form: &TopicRename) -> Result<Topic> {
        self.api.rename_topic(&self.token, id, form).await
    }

    async fn topic_move(&self, id: &str, form: &TopicMove) -> Result<Topic> {
        self.api.move_topic(&self.token, id, form).await
    }

    async fn topic_delete(&self, id: &str, recursive: bool) -> Result<()> {
        self.api.delete_topic(&self.token, id, recursive).await
    }

    async fn topic_file_capture(&self, id: &str, capture: &CaptureId) -> Result<()> {
        self.api
            .file_topic_capture(&self.token, id, capture.as_str())
            .await
    }

    async fn topic_unfile_capture(&self, id: &str, capture: &CaptureId) -> Result<()> {
        self.api
            .unfile_topic_capture(&self.token, id, capture.as_str())
            .await
    }
}
