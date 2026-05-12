#[cfg(test)]
mod tests {
    use cortex_core::write_executor::{
        WriteExecutionBlocker, WriteExecutionBlockerCode, WriteExecutionDecision,
        WriteExecutionRequest, WriteExecutorMode, WriteExecutorState,
    };
    use cortex_core::write_plan::{
        WritePlanApproval, WritePlanDirtyTreePolicyStatus, WritePlanPathPolicyStatus,
    };

    fn fixture_request() -> WriteExecutionRequest {
        WriteExecutionRequest {
            plan_id: "plan-fixture".to_string(),
            requested_by: "test.write_executor".to_string(),
            mode: WriteExecutorMode::FixtureOnly,
            path_policy_status: WritePlanPathPolicyStatus::Allowed,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            approval_required: WritePlanApproval::DryRunPlan,
            allow_fixture_dirty_tree: true,
            ..WriteExecutionRequest::default()
        }
    }

    #[test]
    fn write_executor_default_state_blocks() {
        let decision = WriteExecutionDecision::default();

        assert_eq!(decision.mode, WriteExecutorMode::Disabled);
        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(!decision.execution_enabled);
        assert!(!decision.production_execution_enabled);
        assert!(!decision.fixture_execution_enabled);
        assert!(!decision.repo_mutation_allowed);
        assert!(decision
            .blockers
            .iter()
            .any(|blocker| blocker.code == WriteExecutionBlockerCode::DisabledByDefault));
    }

    #[test]
    fn write_executor_production_mode_blocks() {
        let request = WriteExecutionRequest {
            mode: WriteExecutorMode::ProductionBlocked,
            ..fixture_request()
        };
        let decision = WriteExecutionDecision::from_request(&request);

        assert_eq!(decision.mode, WriteExecutorMode::ProductionBlocked);
        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(!decision.production_execution_enabled);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteExecutionBlockerCode::ProductionExecutionBlocked
        }));
    }

    #[test]
    fn write_executor_fixture_mode_allowed_only_when_explicit() {
        let disabled = WriteExecutionDecision::default();
        let fixture = WriteExecutionDecision::from_request(&fixture_request());

        assert!(!disabled.fixture_execution_enabled);
        assert!(fixture.fixture_execution_enabled);
        assert_eq!(fixture.state, WriteExecutorState::Planned);
        assert!(fixture.blockers.is_empty());
        assert!(!fixture.execution_enabled);
    }

    #[test]
    fn write_executor_unsafe_path_blocks() {
        let mut decision = WriteExecutionDecision::from_request(&fixture_request());
        decision.add_blocker(WriteExecutionBlocker::unsafe_path());

        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(decision
            .blockers
            .iter()
            .any(|blocker| blocker.code == WriteExecutionBlockerCode::UnsafePath));
    }

    #[test]
    fn write_executor_missing_approval_blocks() {
        let mut decision = WriteExecutionDecision::from_request(&fixture_request());
        decision.add_blocker(WriteExecutionBlocker::missing_approval());

        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteExecutionBlockerCode::MissingApproval
        }));
    }

    #[test]
    fn write_executor_dirty_tree_blocks_production_but_not_allowed_fixture_preview() {
        let production_blockers = WriteExecutionDecision::dirty_tree_blockers(
            WriteExecutorMode::ProductionBlocked,
            WritePlanDirtyTreePolicyStatus::Dirty,
            true,
        );
        let fixture_blockers = WriteExecutionDecision::dirty_tree_blockers(
            WriteExecutorMode::FixtureOnly,
            WritePlanDirtyTreePolicyStatus::Dirty,
            true,
        );
        let fixture_blocked = WriteExecutionDecision::dirty_tree_blockers(
            WriteExecutorMode::FixtureOnly,
            WritePlanDirtyTreePolicyStatus::Dirty,
            false,
        );

        assert!(production_blockers.iter().any(|blocker| {
            blocker.code == WriteExecutionBlockerCode::DirtyTreeNotClean
        }));
        assert!(fixture_blockers.is_empty());
        assert!(fixture_blocked.iter().any(|blocker| {
            blocker.code == WriteExecutionBlockerCode::DirtyTreeNotClean
        }));
    }

    #[test]
    fn write_executor_production_execution_enabled_is_always_false() {
        let disabled = WriteExecutionDecision::default();
        let fixture = WriteExecutionDecision::from_request(&fixture_request());
        let production = WriteExecutionDecision::from_request(&WriteExecutionRequest {
            mode: WriteExecutorMode::ProductionBlocked,
            ..fixture_request()
        });

        assert!(!disabled.production_execution_enabled);
        assert!(!fixture.production_execution_enabled);
        assert!(!production.production_execution_enabled);
    }
}