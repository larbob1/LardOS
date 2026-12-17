//! Shared bootstrap vocabulary. Not a security enforcement implementation.
#![forbid(unsafe_code)]

pub mod acquisition;
pub mod authorization;
pub mod lifecycle;
pub mod mock_controller;
pub mod mock_workflow;
pub mod platform;
pub mod project_context;
pub mod protocol;
pub mod reply_wire;
pub mod repository_budget;
pub mod repository_permissions;
pub mod repository_remote;
pub mod stop_gate;
pub mod wire;

/// Describes the intentionally inert first development checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootstrapStatus;

impl BootstrapStatus {
    /// No execution capability is implemented at this checkpoint.
    pub const fn execution_enabled(self) -> bool {
        false
    }

    /// No live provider connection is implemented at this checkpoint.
    pub const fn live_providers_enabled(self) -> bool {
        false
    }

    /// A stable human-readable bootstrap report, not a runtime security attestation.
    pub const fn report(self) -> &'static str {
        "LardOS bootstrap: execution=disabled; live_providers=disabled; security_acceptance=not_tested"
    }
}

#[cfg(test)]
mod tests {
    use super::BootstrapStatus;

    #[test]
    fn bootstrap_has_no_execution_or_live_provider_capability() {
        let status = BootstrapStatus;
        assert!(!status.execution_enabled());
        assert!(!status.live_providers_enabled());
    }

    #[test]
    fn report_does_not_claim_security_acceptance() {
        assert!(BootstrapStatus
            .report()
            .contains("security_acceptance=not_tested"));
    }
}
