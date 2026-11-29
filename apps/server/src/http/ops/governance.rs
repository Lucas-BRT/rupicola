use super::ServerOps;
use crate::{
    domain::ApiError,
    services::{design, design_systems, fixes, problems, selections, topics},
};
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
impl ProblemReadOps for ServerOps {
    async fn problem_list(&self, project: &ProjectId) -> Result<Vec<ProblemSummary>, ApiError> {
        problems::list(&self.state, &self.principal, project).await
    }

    async fn problem_list_detailed(&self, project: &ProjectId) -> Result<Vec<Problem>, ApiError> {
        problems::list_details(&self.state, &self.principal, project).await
    }

    async fn problem_get(&self, id: &ProblemId) -> Result<Problem, ApiError> {
        problems::get(&self.state, &self.principal, id).await
    }
}

#[async_trait]
impl ProblemWriteOps for ServerOps {
    async fn problem_create(
        &self,
        project: &ProjectId,
        form: &NewProblem,
    ) -> Result<Problem, ApiError> {
        problems::create(&self.state, &self.principal, project, form).await
    }

    async fn problem_delete(&self, id: &ProblemId) -> Result<(), ApiError> {
        problems::delete(&self.state, &self.principal, id).await
    }

    async fn problem_triage(
        &self,
        id: &ProblemId,
        patch: &ProblemPatch,
    ) -> Result<Problem, ApiError> {
        problems::update(&self.state, &self.principal, id, patch).await
    }

    async fn problem_comment(
        &self,
        id: &ProblemId,
        form: &NewComment,
    ) -> Result<Comment, ApiError> {
        problems::comment(&self.state, &self.principal, id, form).await
    }

    async fn problem_analyze(
        &self,
        project: &ProjectId,
        capture: &CaptureId,
    ) -> Result<Vec<Problem>, ApiError> {
        problems::analyze_capture(&self.state, &self.principal, project, capture.as_str()).await
    }
}

#[async_trait]
impl ProblemSelectionOps for ServerOps {
    async fn problem_cite_selection(
        &self,
        id: &ProblemId,
        selection: &SelectionId,
    ) -> Result<Problem, ApiError> {
        problems::cite_selection(&self.state, &self.principal, id, selection.as_str()).await
    }

    async fn problem_uncite_selection(
        &self,
        id: &ProblemId,
        selection: &SelectionId,
    ) -> Result<Problem, ApiError> {
        problems::uncite_selection(&self.state, &self.principal, id, selection.as_str()).await
    }
}

#[async_trait]
impl FixReadOps for ServerOps {
    async fn fix_list(&self, project: &ProjectId) -> Result<Vec<FixSummary>, ApiError> {
        fixes::list(&self.state, &self.principal, project).await
    }

    async fn fix_list_detailed(&self, project: &ProjectId) -> Result<Vec<Fix>, ApiError> {
        fixes::list_details(&self.state, &self.principal, project).await
    }

    async fn fix_get(&self, id: &FixId) -> Result<Fix, ApiError> {
        fixes::get(&self.state, &self.principal, id).await
    }
}

#[async_trait]
impl FixWriteOps for ServerOps {
    async fn fix_create(&self, project: &ProjectId, form: &NewFix) -> Result<Fix, ApiError> {
        fixes::create(&self.state, &self.principal, project, form).await
    }

    async fn fix_step(&self, id: &FixId, form: &NewStep) -> Result<Step, ApiError> {
        fixes::add_step(&self.state, &self.principal, id, form.clone()).await
    }

    async fn fix_review(&self, id: &FixId, form: &NewReview) -> Result<Fix, ApiError> {
        fixes::review(&self.state, &self.principal, id, form).await
    }
}

#[async_trait]
impl FixSelectionOps for ServerOps {
    async fn fix_cite_selection(
        &self,
        id: &FixId,
        selection: &SelectionId,
        link: &FixSelectionLink,
    ) -> Result<Fix, ApiError> {
        fixes::cite_selection(&self.state, &self.principal, id, selection.as_str(), link).await
    }

    async fn fix_uncite_selection(
        &self,
        id: &FixId,
        selection: &SelectionId,
    ) -> Result<Fix, ApiError> {
        fixes::uncite_selection(&self.state, &self.principal, id, selection.as_str()).await
    }
}

#[async_trait]
impl SelectionOps for ServerOps {
    async fn selection_create(
        &self,
        project: &ProjectId,
        form: &NewSelection,
    ) -> Result<Selection, ApiError> {
        selections::create(&self.state, &self.principal, project, form).await
    }

    async fn selection_get(&self, id: &SelectionId) -> Result<Selection, ApiError> {
        selections::get(&self.state, &self.principal, id).await
    }
}

#[async_trait]
impl DesignLogOps for ServerOps {
    async fn design_list(&self, project: &ProjectId) -> Result<Vec<DesignEntry>, ApiError> {
        design::list(&self.state, &self.principal, project).await
    }

    async fn design_record(
        &self,
        project: &ProjectId,
        form: &NewDesignEntry,
    ) -> Result<DesignEntry, ApiError> {
        design::create(&self.state, &self.principal, project, form.clone()).await
    }
}

#[async_trait]
impl DesignSystemReadOps for ServerOps {
    async fn design_system_list(&self, project: &ProjectId) -> Result<SystemList, ApiError> {
        design_systems::list(&self.state, &self.principal, project).await
    }

    async fn design_system_get(
        &self,
        project: &ProjectId,
        version: &str,
    ) -> Result<SystemVersion, ApiError> {
        design_systems::get(&self.state, &self.principal, project, version).await
    }
}

#[async_trait]
impl DesignSystemWriteOps for ServerOps {
    async fn design_system_create(&self, project: &ProjectId) -> Result<SystemVersion, ApiError> {
        design_systems::create(&self.state, &self.principal, project).await
    }

    async fn design_system_edit(
        &self,
        project: &ProjectId,
        version: &str,
        edit: &DocumentEdit,
    ) -> Result<SystemVersion, ApiError> {
        design_systems::edit(&self.state, &self.principal, project, version, edit.clone()).await
    }

    async fn design_system_act(
        &self,
        project: &ProjectId,
        version: &str,
        form: &SystemActionForm,
    ) -> Result<SystemVersion, ApiError> {
        design_systems::act(&self.state, &self.principal, project, version, form).await
    }
}

#[async_trait]
impl TopicReadOps for ServerOps {
    async fn topic_tree(&self, project: &ProjectId) -> Result<TopicTree, ApiError> {
        topics::tree(&self.state, &self.principal, project).await
    }

    async fn topic_captures(
        &self,
        id: &str,
        direct: bool,
    ) -> Result<Vec<CaptureSummary>, ApiError> {
        topics::captures(&self.state, &self.principal, id, direct).await
    }
}

#[async_trait]
impl TopicWriteOps for ServerOps {
    async fn topic_create(&self, project: &ProjectId, form: &NewTopic) -> Result<Topic, ApiError> {
        topics::create(&self.state, &self.principal, project, form)
            .await
            .map(|(topic, _)| topic)
    }

    async fn topic_rename(&self, id: &str, form: &TopicRename) -> Result<Topic, ApiError> {
        topics::rename(
            &self.state,
            &self.principal,
            id,
            &form.name,
            form.generation,
        )
        .await
    }

    async fn topic_move(&self, id: &str, form: &TopicMove) -> Result<Topic, ApiError> {
        topics::move_to(&self.state, &self.principal, id, form).await
    }

    async fn topic_delete(&self, id: &str, recursive: bool) -> Result<(), ApiError> {
        topics::remove(&self.state, &self.principal, id, recursive).await
    }

    async fn topic_file_capture(&self, id: &str, capture: &CaptureId) -> Result<(), ApiError> {
        topics::file(&self.state, &self.principal, id, capture).await
    }

    async fn topic_unfile_capture(&self, id: &str, capture: &CaptureId) -> Result<(), ApiError> {
        topics::unfile(&self.state, &self.principal, id, capture).await
    }
}
