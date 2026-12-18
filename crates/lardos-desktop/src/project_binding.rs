//! Presentation-only contract; no storage, authorization or execution.
#![allow(dead_code)]

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ProjectId(pub(crate) String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectTile {
    pub id: ProjectId,
    pub name: String,
    pub scope: String,
    pub status: String,
    pub progress_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProjectList {
    Unavailable,
    Ready(Vec<ProjectTile>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectSnapshot {
    // Controller-issued revision; never used as authorization.
    pub revision: u64,
    pub projects: ProjectList,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenProject {
    pub id: ProjectId,
    pub observed_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OpenOutcome {
    Confirmed(ProjectId),
    Rejected,
    Unavailable,
}

/// Adapter boundary only. Implementations must delegate to the controller.
/// Selection must revalidate owner authorization, active lease and Stop state.
pub(crate) trait ProjectBinding {
    fn snapshot(&mut self) -> ProjectSnapshot;
    fn open(&mut self, request: OpenProject) -> OpenOutcome;
}

impl ProjectSnapshot {
    /// An unavailable snapshot or unknown ID cannot produce a selection request.
    pub(crate) fn request_open(&self, id: &ProjectId) -> Option<OpenProject> {
        match &self.projects {
            ProjectList::Ready(tiles) if tiles.iter().any(|tile| &tile.id == id) => {
                Some(OpenProject { id: id.clone(), observed_revision: self.revision })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_and_empty_are_distinct_and_cannot_open() {
        let id = ProjectId("fixture-1".into());
        let unavailable = ProjectSnapshot { revision: 1, projects: ProjectList::Unavailable };
        let empty = ProjectSnapshot { revision: 1, projects: ProjectList::Ready(vec![]) };
        assert_ne!(unavailable, empty);
        assert_eq!(unavailable.request_open(&id), None);
        assert_eq!(empty.request_open(&id), None);
    }

    #[test]
    fn selection_uses_identity_not_display_name() {
        let id = ProjectId("fixture-1".into());
        let snapshot = ProjectSnapshot {
            revision: 7,
            projects: ProjectList::Ready(vec![ProjectTile {
                id: id.clone(), name: "same name".into(), scope: "Local".into(),
                status: "Registered".into(), progress_percent: None,
            }]),
        };
        assert_eq!(snapshot.request_open(&id), Some(OpenProject { id, observed_revision: 7 }));
        assert_eq!(snapshot.request_open(&ProjectId("same name".into())), None);
    }
}

/// Existing development fixtures, deliberately separate from registered projects.
pub(crate) fn fixture_snapshot() -> ProjectSnapshot {
    ProjectSnapshot {
        revision: 0,
        projects: ProjectList::Ready(vec![
            ProjectTile {
                id: ProjectId("fixture:lardos".into()),
                name: "LardOS".into(),
                scope: "Local chat".into(),
                status: "Self-development disabled".into(),
                progress_percent: None,
            },
            ProjectTile {
                id: ProjectId("fixture:addition".into()),
                name: "Addition fixture".into(),
                scope: "Disposable Git project".into(),
                status: "One supervised task".into(),
                progress_percent: None,
            },
        ]),
    }
}

/// Presentation cache for registered projects only. Never grants authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum RegistryStatus {
    #[default]
    NotConnected,
    RefreshPending,
    Unavailable,
    InvalidSnapshot,
    Empty,
    Ready,
}

#[derive(Debug, Default)]
pub(crate) struct RegisteredProjects {
    latest: Option<ProjectSnapshot>,
    required_revision: u64,
    available: bool,
    status: RegistryStatus,
    connection_epoch: u64,
    epoch_exhausted: bool,
}

impl RegisteredProjects {
    /// Called only for a controller-confirmed committed registration.
    fn registration_committed(&mut self, revision: u64) {
        self.required_revision = self.required_revision.max(revision);
        if self.latest.as_ref().map_or(true, |s| s.revision < self.required_revision) {
            self.available = false;
            self.status = RegistryStatus::RefreshPending;
        }
    }

    pub(crate) fn status(&self) -> RegistryStatus { self.status }

    /// Invalidate all presentation state on disconnect or controller replacement.
    /// Epochs are local correlation tokens, not controller authorization.
    pub(crate) fn disconnect(&mut self) {
        self.latest = None;
        self.required_revision = 0;
        self.available = false;
        self.status = RegistryStatus::NotConnected;
        match self.connection_epoch.checked_add(1) {
            Some(epoch) => self.connection_epoch = epoch,
            None => self.epoch_exhausted = true,
        }
    }

    pub(crate) fn connection_epoch(&self) -> Option<u64> {
        (!self.epoch_exhausted).then_some(self.connection_epoch)
    }

    pub(crate) fn refresh_for_connection(&mut self, epoch: u64, snapshot: ProjectSnapshot) -> bool {
        if self.connection_epoch() != Some(epoch) {
            return false;
        }
        self.refresh(snapshot)
    }

    pub(crate) fn registration_for_connection(&mut self, epoch: u64, revision: u64) -> bool {
        if self.connection_epoch() != Some(epoch) {
            return false;
        }
        self.registration_committed(revision);
        true
    }

    fn refresh(&mut self, snapshot: ProjectSnapshot) -> bool {
        if self.epoch_exhausted {
            return false;
        }
        if snapshot.revision < self.required_revision
            || self.latest.as_ref().is_some_and(|s| snapshot.revision < s.revision) {
            return false;
        }
        // Even unavailable or invalid newer responses advance the revision floor.
        self.required_revision = self.required_revision.max(snapshot.revision);
        match &snapshot.projects {
            ProjectList::Unavailable => {
                self.status = RegistryStatus::Unavailable;
                self.available = false;
                false
            }
            ProjectList::Ready(tiles) => {
                let mut ids = std::collections::HashSet::new();
                if tiles.len() > 256 || tiles.iter().any(|tile| {
                    !ids.insert(&tile.id)
                        || tile.id.0.is_empty() || tile.id.0.len() > 256
                        || tile.id.registered_id().is_none()
                        || tile.name.is_empty() || tile.name.len() > 256
                        || tile.scope.len() > 256 || tile.status.len() > 256
                        || tile.progress_percent.is_some_and(|p| p > 100)
                        || [&tile.id.0, &tile.name, &tile.scope, &tile.status]
                            .iter().any(|s| s.chars().any(char::is_control))
                }) {
                    self.status = RegistryStatus::InvalidSnapshot;
                    self.available = false;
                    return false;
                }
                if self.latest.as_ref().is_some_and(|s| s.revision == snapshot.revision && s != &snapshot) {
                    self.status = RegistryStatus::InvalidSnapshot;
                    self.available = false;
                    return false;
                }
                self.status = if tiles.is_empty() { RegistryStatus::Empty } else { RegistryStatus::Ready };
                self.latest = Some(snapshot);
                self.available = true;
                true
            }
        }
    }

    /// Display generation only. Opening still requires the controller to
    /// revalidate its own committed registry and the pinned Git checkout.
    pub(crate) fn observed_revision(&self) -> Option<u64> {
        if !self.available { return None; }
        self.latest.as_ref().map(|snapshot| snapshot.revision)
            .filter(|revision| *revision > 0)
    }

    pub(crate) fn visible(&self) -> &[ProjectTile] {
        if self.available {
            if let Some(ProjectSnapshot { projects: ProjectList::Ready(tiles), .. }) = &self.latest {
                return tiles;
            }
        }
        &[]
    }
}

/// Convert controller-owned registry records into display-only tiles.
/// This does not grant a lease, open a directory or authorize a model tool.
pub(crate) fn snapshot_from_registry(
    revision: u64,
    projects: &[lardos_controller::local_projects::LocalProject],
) -> ProjectSnapshot {
    let tiles = projects.iter().map(|project| ProjectTile {
        id: ProjectId::from_registered(project.id),
        name: project.repository.name.clone(),
        scope: "Local".into(),
        status: format!("{:?}", project.sync_status),
        progress_percent: None,
    }).collect();
    ProjectSnapshot { revision, projects: ProjectList::Ready(tiles) }
}

#[cfg(test)]
mod registry_adapter_tests {
    use super::*;
    use lardos_controller::local_projects::{
        LocalProject, RepositoryMetadata, RepositorySyncStatus,
    };

    fn project(id: i64) -> LocalProject {
        LocalProject {
            id,
            repository: RepositoryMetadata {
                name: format!("repository-{id}"),
                remote_url: "https://github.com/example/repository".into(),
                relative_path: format!("repositories/{id}"),
                branch: Some("dev".into()),
                revision: "a".repeat(40),
            },
            sync_status: RepositorySyncStatus::Registered,
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn controller_registry_records_keep_ids_and_revision() {
        let snapshot = snapshot_from_registry(42, &[project(3), project(7)]);
        assert_eq!(snapshot.revision, 42);
        let ProjectList::Ready(tiles) = snapshot.projects else { panic!("registry unavailable"); };
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].id.registered_id(), Some(3));
        assert_eq!(tiles[1].id.registered_id(), Some(7));
        assert_eq!(tiles[0].status, "Registered");
    }

    #[test]
    fn invalid_controller_identity_is_not_presented_as_openable() {
        let mut cache = RegisteredProjects::default();
        let snapshot = snapshot_from_registry(1, &[project(0)]);
        assert!(!cache.refresh(snapshot));
        assert!(cache.visible().is_empty());
        assert_eq!(cache.status(), RegistryStatus::InvalidSnapshot);
    }
}

#[cfg(test)]
fn registered_test_snapshot() -> ProjectSnapshot {
    ProjectSnapshot {
        revision: 0,
        projects: ProjectList::Ready(vec![
            ProjectTile {
                id: ProjectId::from_registered(1),
                name: "First local repository".into(),
                scope: "Local".into(),
                status: "Registered".into(),
                progress_percent: None,
            },
            ProjectTile {
                id: ProjectId::from_registered(2),
                name: "Second local repository".into(),
                scope: "Local".into(),
                status: "Registered".into(),
                progress_percent: None,
            },
        ]),
    }
}

#[cfg(test)]
mod refresh_tests {
    use super::*;

    #[test]
    fn registration_requires_fresh_snapshot() {
        let mut state = RegisteredProjects::default();
        let mut snapshot = registered_test_snapshot();
        assert!(state.refresh(snapshot.clone()));
        assert_eq!(state.visible().len(), 2);
        state.registration_committed(1);
        assert!(state.visible().is_empty());
        assert!(!state.refresh(snapshot.clone()));
        snapshot.revision = 1;
        assert!(state.refresh(snapshot));
        assert_eq!(state.visible().len(), 2);
    }

    #[test]
    fn unavailable_does_not_reset_revision_floor() {
        let mut state = RegisteredProjects::default();
        state.registration_committed(4);
        assert!(!state.refresh(ProjectSnapshot { revision: 4, projects: ProjectList::Unavailable }));
        assert!(!state.refresh(registered_test_snapshot()));
        assert!(state.visible().is_empty());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SelectionStatus {
    Confirmed(ProjectId),
    SnapshotUnavailable,
    UnknownProject,
    Rejected,
    ControllerUnavailable,
    MismatchedConfirmation,
}

impl RegisteredProjects {
    /// Synchronous presentation adapter. Only an independently authorized
    /// controller implementation may be supplied in the desktop integration.
    /// The returned ID is for navigation, not a lease or authorization grant.
    pub(crate) fn open_confirmed(
        &self,
        binding: &mut impl ProjectBinding,
        id: &ProjectId,
    ) -> Option<ProjectId> {
        match self.selection_status(binding, id) {
            SelectionStatus::Confirmed(id) => Some(id),
            _ => None,
        }
    }

    pub(crate) fn selection_status(
        &self,
        binding: &mut impl ProjectBinding,
        id: &ProjectId,
    ) -> SelectionStatus {
        if !self.available {
            return SelectionStatus::SnapshotUnavailable;
        }
        let Some(request) = self.latest.as_ref().and_then(|s| s.request_open(id)) else {
            return SelectionStatus::UnknownProject;
        };
        // Never dispatch a click using only a cached presentation snapshot.
        // Re-fetch the controller view, reject stale revisions and identity
        // changes, and let the controller independently authorize the open.
        let current = binding.snapshot();
        if current.revision != request.observed_revision
            || self.latest.as_ref() != Some(&current)
        {
            return SelectionStatus::SnapshotUnavailable;
        }
        match &current.projects {
            ProjectList::Ready(tiles)
                if tiles.len() <= 256
                    && tiles.iter().filter(|tile| &tile.id == id).count() == 1
                    && tiles.iter().all(|tile| tile.id.registered_id().is_some()) => {}
            _ => return SelectionStatus::SnapshotUnavailable,
        }
        match binding.open(request) {
            OpenOutcome::Confirmed(confirmed) if &confirmed == id => SelectionStatus::Confirmed(confirmed),
            OpenOutcome::Confirmed(_) => SelectionStatus::MismatchedConfirmation,
            OpenOutcome::Rejected => SelectionStatus::Rejected,
            OpenOutcome::Unavailable => SelectionStatus::ControllerUnavailable,
        }
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;

    struct FixtureBinding {
        outcome: OpenOutcome,
        calls: usize,
        snapshot: ProjectSnapshot,
    }

    impl ProjectBinding for FixtureBinding {
        fn snapshot(&mut self) -> ProjectSnapshot {
            self.snapshot.clone()
        }

        fn open(&mut self, _: OpenProject) -> OpenOutcome {
            self.calls += 1;
            self.outcome.clone()
        }
    }

    #[test]
    fn selection_requires_matching_confirmation_and_current_snapshot() {
        let mut state = RegisteredProjects::default();
        let snapshot = registered_test_snapshot();
        let id = match &snapshot.projects {
            ProjectList::Ready(tiles) => tiles[0].id.clone(),
            _ => unreachable!(),
        };
        assert!(state.refresh(snapshot));
        let mut binding = FixtureBinding {
            outcome: OpenOutcome::Confirmed(ProjectId("different".into())),
            calls: 0,
            snapshot: registered_test_snapshot(),
        };
        assert_eq!(state.open_confirmed(&mut binding, &id), None);
        binding.outcome = OpenOutcome::Rejected;
        assert_eq!(state.open_confirmed(&mut binding, &id), None);
        binding.outcome = OpenOutcome::Confirmed(id.clone());
        assert_eq!(state.open_confirmed(&mut binding, &id), Some(id.clone()));
        state.registration_committed(1);
        assert_eq!(state.open_confirmed(&mut binding, &id), None);
        assert_eq!(binding.calls, 3);
        binding.snapshot.revision += 1;
        assert_eq!(state.selection_status(&mut binding, &id), SelectionStatus::SnapshotUnavailable);
        assert_eq!(binding.calls, 3);
        binding.snapshot.revision -= 1;
        if let ProjectList::Ready(tiles) = &mut binding.snapshot.projects {
            tiles[0].name = "Changed without revision".into();
        }
        assert_eq!(state.selection_status(&mut binding, &id), SelectionStatus::SnapshotUnavailable);
        assert_eq!(binding.calls, 3);
    }
}

#[cfg(test)]
mod status_tests {
    use super::*;

    #[test]
    fn registry_status_distinguishes_empty_pending_and_unavailable() {
        let mut state = RegisteredProjects::default();
        assert_eq!(state.status(), RegistryStatus::NotConnected);
        assert!(state.refresh(ProjectSnapshot { revision: 1, projects: ProjectList::Ready(vec![]) }));
        assert_eq!(state.status(), RegistryStatus::Empty);
        state.registration_committed(2);
        assert_eq!(state.status(), RegistryStatus::RefreshPending);
        assert!(!state.refresh(ProjectSnapshot { revision: 1, projects: ProjectList::Ready(vec![]) }));
        assert_eq!(state.status(), RegistryStatus::RefreshPending);
        assert!(!state.refresh(ProjectSnapshot { revision: 2, projects: ProjectList::Unavailable }));
        assert_eq!(state.status(), RegistryStatus::Unavailable);
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn reconnect_discards_old_records_and_late_events() {
        let mut state = RegisteredProjects::default();
        let old = state.connection_epoch().unwrap();
        let mut snapshot = registered_test_snapshot();
        snapshot.revision = 9;
        assert!(state.refresh_for_connection(old, snapshot.clone()));
        state.disconnect();
        assert!(state.visible().is_empty());
        assert_eq!(state.status(), RegistryStatus::NotConnected);
        let new = state.connection_epoch().unwrap();
        assert_ne!(old, new);
        assert!(!state.refresh_for_connection(old, snapshot));
        assert!(!state.registration_for_connection(old, 99));
        assert!(state.refresh_for_connection(new, registered_test_snapshot()));
        assert_eq!(state.visible().len(), 2);
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn newer_unavailable_snapshot_prevents_older_replay() {
        let mut state = RegisteredProjects::default();
        assert!(state.refresh(registered_test_snapshot()));
        assert!(!state.refresh(ProjectSnapshot { revision: 3, projects: ProjectList::Unavailable }));
        assert!(!state.refresh(registered_test_snapshot()));
        assert!(state.visible().is_empty());
    }

    #[test]
    fn duplicate_and_invalid_metadata_are_rejected() {
        let mut state = RegisteredProjects::default();
        let mut snapshot = registered_test_snapshot();
        if let ProjectList::Ready(tiles) = &mut snapshot.projects {
            tiles.push(tiles[0].clone());
        }
        assert!(!state.refresh(snapshot));
        assert_eq!(state.status(), RegistryStatus::InvalidSnapshot);
        let mut snapshot = registered_test_snapshot();
        if let ProjectList::Ready(tiles) = &mut snapshot.projects {
            tiles[0].progress_percent = Some(101);
        }
        assert!(!state.refresh(snapshot));
        assert!(state.visible().is_empty());
    }
}

impl ProjectId {
    /// Presentation encoding of Agent 2's candidate i64 controller identity.
    /// Never use this conversion as authorization.
    pub(crate) fn from_registered(id: i64) -> Self {
        Self(format!("registered:{id}"))
    }

    pub(crate) fn registered_id(&self) -> Option<i64> {
        let id: i64 = self.0.strip_prefix("registered:")?.parse().ok()?;
        (id > 0 && Self::from_registered(id) == *self).then_some(id)
    }
}

#[cfg(test)]
mod identity_contract_tests {
    use super::*;

    #[test]
    fn invalid_registered_id_blocks_snapshot_and_selection() {
        for bad in ["registered:0", "registered:-1", "registered:01", "registered:+1", "fixture:lardos", "other"] {
            let mut state = RegisteredProjects::default();
            let snapshot = ProjectSnapshot {
                revision: 1,
                projects: ProjectList::Ready(vec![ProjectTile {
                    id: ProjectId(bad.into()),
                    name: "invalid registration".into(),
                    scope: "Local".into(),
                    status: "Registered".into(),
                    progress_percent: None,
                }]),
            };
            assert!(!state.refresh(snapshot));
            assert_eq!(state.status(), RegistryStatus::InvalidSnapshot);
            assert!(state.visible().is_empty());
        }
    }

    #[test]
    fn registered_ids_round_trip_without_fixture_aliases() {
        for id in [i64::MIN, -1, 0, 1, i64::MAX] {
            assert_eq!(ProjectId::from_registered(id).registered_id(), (id > 0).then_some(id));
        }
        for value in ["fixture:lardos", "registered:01", "registered:+1", "registered:"] {
            assert_eq!(ProjectId(value.into()).registered_id(), None);
        }
    }
}
