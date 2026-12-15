//! Synthetic platform preflight model. Does not probe or enforce OS capabilities.
//! Values are fixture observations, never trusted production attestations.

/// Deliberately conservative interpretation of the 2 GB minimum reserve.
pub const STORAGE_RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    Unknown,
    Unsupported,
    Observed,
    Enforced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filesystem {
    NativeExt4,
    Exfat,
    Experimental,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformFixture {
    pub filesystem: Filesystem,
    pub root_identity_verified: bool,
    pub root_available: bool,
    pub free_bytes: Option<u64>,
    pub root_confinement: Evidence,
    pub owned_process_cleanup: Evidence,
    pub controller_loss_cleanup: Evidence,
    pub cpu_limit: Evidence,
    pub memory_limit: Evidence,
    pub process_limit: Evidence,
    pub gpu_memory_limit: Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MockBudget {
    pub cpu_millicores: u32,
    pub memory_bytes: u64,
    pub processes: u32,
    pub gpu_memory_bytes: Option<u64>,
    pub storage_headroom_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    RootConfinement,
    OwnedProcessCleanup,
    ControllerLossCleanup,
    CpuLimit,
    MemoryLimit,
    ProcessLimit,
    GpuMemoryLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocker {
    RootUnavailable,
    RootIdentityUnverified,
    UnsupportedFilesystem,
    InvalidBudget,
    StorageUnknown,
    StorageOverflow,
    InsufficientStorage,
    NotEnforced(Requirement, Evidence),
}

/// Check synthetic prerequisites only. Success conveys no execution permission.
/// No fallback path, disk writes, privileged operations or actual workload launch.
pub fn check_fixture(platform: &PlatformFixture, budget: MockBudget) -> Result<(), Blocker> {
    if !platform.root_available {
        return Err(Blocker::RootUnavailable);
    }
    if !platform.root_identity_verified {
        return Err(Blocker::RootIdentityUnverified);
    }
    if platform.filesystem != Filesystem::NativeExt4 {
        return Err(Blocker::UnsupportedFilesystem);
    }
    if budget.cpu_millicores == 0
        || budget.memory_bytes == 0
        || budget.processes == 0
        || budget.gpu_memory_bytes == Some(0)
        || budget.storage_headroom_bytes == 0
    {
        return Err(Blocker::InvalidBudget);
    }

    let free = platform.free_bytes.ok_or(Blocker::StorageUnknown)?;
    let required = STORAGE_RESERVE_BYTES
        .checked_add(budget.storage_headroom_bytes)
        .ok_or(Blocker::StorageOverflow)?;
    if free < required {
        return Err(Blocker::InsufficientStorage);
    }

    for (requirement, evidence) in [
        (Requirement::RootConfinement, platform.root_confinement),
        (
            Requirement::OwnedProcessCleanup,
            platform.owned_process_cleanup,
        ),
        (
            Requirement::ControllerLossCleanup,
            platform.controller_loss_cleanup,
        ),
        (Requirement::CpuLimit, platform.cpu_limit),
        (Requirement::MemoryLimit, platform.memory_limit),
        (Requirement::ProcessLimit, platform.process_limit),
    ] {
        require_enforced(requirement, evidence)?;
    }
    if budget.gpu_memory_bytes.is_some() {
        require_enforced(Requirement::GpuMemoryLimit, platform.gpu_memory_limit)?;
    }
    Ok(())
}

fn require_enforced(requirement: Requirement, evidence: Evidence) -> Result<(), Blocker> {
    if evidence == Evidence::Enforced {
        Ok(())
    } else {
        Err(Blocker::NotEnforced(requirement, evidence))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PlatformFixture {
        PlatformFixture {
            filesystem: Filesystem::NativeExt4,
            root_identity_verified: true,
            root_available: true,
            free_bytes: Some(STORAGE_RESERVE_BYTES + 1024),
            root_confinement: Evidence::Enforced,
            owned_process_cleanup: Evidence::Enforced,
            controller_loss_cleanup: Evidence::Enforced,
            cpu_limit: Evidence::Enforced,
            memory_limit: Evidence::Enforced,
            process_limit: Evidence::Enforced,
            gpu_memory_limit: Evidence::Unknown,
        }
    }

    fn budget() -> MockBudget {
        MockBudget {
            cpu_millicores: 500,
            memory_bytes: 128 * 1024 * 1024,
            processes: 8,
            gpu_memory_bytes: None,
            storage_headroom_bytes: 1024,
        }
    }

    #[test]
    fn fully_satisfied_cpu_fixture_passes_preflight_only() {
        assert_eq!(check_fixture(&fixture(), budget()), Ok(()));
    }

    #[test]
    fn missing_root_or_identity_blocks() {
        let mut platform = fixture();
        platform.root_available = false;
        assert_eq!(
            check_fixture(&platform, budget()),
            Err(Blocker::RootUnavailable)
        );
        platform = fixture();
        platform.root_identity_verified = false;
        assert_eq!(
            check_fixture(&platform, budget()),
            Err(Blocker::RootIdentityUnverified)
        );
    }

    #[test]
    fn unsupported_or_unknown_filesystem_blocks() {
        for filesystem in [
            Filesystem::Exfat,
            Filesystem::Experimental,
            Filesystem::Unknown,
        ] {
            let platform = PlatformFixture {
                filesystem,
                ..fixture()
            };
            assert_eq!(
                check_fixture(&platform, budget()),
                Err(Blocker::UnsupportedFilesystem)
            );
        }
    }

    #[test]
    fn storage_reserve_and_headroom_are_both_required() {
        let mut platform = fixture();
        platform.free_bytes = None;
        assert_eq!(
            check_fixture(&platform, budget()),
            Err(Blocker::StorageUnknown)
        );
        platform.free_bytes = Some(STORAGE_RESERVE_BYTES + 1023);
        assert_eq!(
            check_fixture(&platform, budget()),
            Err(Blocker::InsufficientStorage)
        );
        platform.free_bytes = Some(STORAGE_RESERVE_BYTES + 1024);
        assert_eq!(check_fixture(&platform, budget()), Ok(()));
    }

    #[test]
    fn overflow_and_zero_limits_are_rejected() {
        let excessive = MockBudget {
            storage_headroom_bytes: u64::MAX,
            ..budget()
        };
        assert_eq!(
            check_fixture(&fixture(), excessive),
            Err(Blocker::StorageOverflow)
        );
        for invalid in [
            MockBudget {
                cpu_millicores: 0,
                ..budget()
            },
            MockBudget {
                memory_bytes: 0,
                ..budget()
            },
            MockBudget {
                processes: 0,
                ..budget()
            },
            MockBudget {
                gpu_memory_bytes: Some(0),
                ..budget()
            },
            MockBudget {
                storage_headroom_bytes: 0,
                ..budget()
            },
        ] {
            assert_eq!(
                check_fixture(&fixture(), invalid),
                Err(Blocker::InvalidBudget)
            );
        }
    }

    #[test]
    fn observed_or_unknown_safety_controls_do_not_count_as_enforced() {
        for evidence in [Evidence::Unknown, Evidence::Unsupported, Evidence::Observed] {
            for (requirement, platform) in [
                (
                    Requirement::RootConfinement,
                    PlatformFixture {
                        root_confinement: evidence,
                        ..fixture()
                    },
                ),
                (
                    Requirement::OwnedProcessCleanup,
                    PlatformFixture {
                        owned_process_cleanup: evidence,
                        ..fixture()
                    },
                ),
                (
                    Requirement::ControllerLossCleanup,
                    PlatformFixture {
                        controller_loss_cleanup: evidence,
                        ..fixture()
                    },
                ),
                (
                    Requirement::CpuLimit,
                    PlatformFixture {
                        cpu_limit: evidence,
                        ..fixture()
                    },
                ),
                (
                    Requirement::MemoryLimit,
                    PlatformFixture {
                        memory_limit: evidence,
                        ..fixture()
                    },
                ),
                (
                    Requirement::ProcessLimit,
                    PlatformFixture {
                        process_limit: evidence,
                        ..fixture()
                    },
                ),
            ] {
                assert_eq!(
                    check_fixture(&platform, budget()),
                    Err(Blocker::NotEnforced(requirement, evidence))
                );
            }
        }
    }

    #[test]
    fn gpu_monitoring_cannot_satisfy_hard_gpu_budget() {
        let gpu = MockBudget {
            gpu_memory_bytes: Some(64 * 1024 * 1024),
            ..budget()
        };
        for evidence in [Evidence::Unknown, Evidence::Unsupported, Evidence::Observed] {
            let platform = PlatformFixture {
                gpu_memory_limit: evidence,
                ..fixture()
            };
            assert_eq!(
                check_fixture(&platform, gpu),
                Err(Blocker::NotEnforced(Requirement::GpuMemoryLimit, evidence))
            );
        }
        let platform = PlatformFixture {
            gpu_memory_limit: Evidence::Enforced,
            ..fixture()
        };
        assert_eq!(check_fixture(&platform, gpu), Ok(()));
    }
}
