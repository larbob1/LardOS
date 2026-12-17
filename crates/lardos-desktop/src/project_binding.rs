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
    Invalid,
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
    selection_sequence: u64,
    pending_selection: Option<SelectionTicket>,
    assembly: Option<RegistryAssembly>,
    refresh_sequence: u64,
}

impl RegisteredProjects {
    /// Called only for a controller-confirmed committed registration.
    fn registration_committed(&mut self, revision: u64) {
        self.assembly = None;
        self.pending_selection = None;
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
        self.assembly = None;
        self.pending_selection = None;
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
        self.assembly = None;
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
        self.pending_selection = None;
        match &snapshot.projects {
            ProjectList::Invalid => {
                self.status = RegistryStatus::InvalidSnapshot;
                self.available = false;
                false
            }
            ProjectList::Unavailable => {
                self.required_revision = self.required_revision.max(snapshot.revision);
                self.status = RegistryStatus::Unavailable;
                self.available = false;
                false
            }
            ProjectList::Ready(tiles) => {
                let mut ids = std::collections::HashSet::new();
                if tiles.len() > 256 || tiles.iter().any(|tile| {
                    !ids.insert(&tile.id)
                        || tile.id.0.is_empty() || tile.id.0.len() > 256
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
                self.required_revision = self.required_revision.max(snapshot.revision);
                self.status = if tiles.is_empty() { RegistryStatus::Empty } else { RegistryStatus::Ready };
                self.latest = Some(snapshot);
                self.available = true;
                true
            }
        }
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

#[cfg(test)]
mod refresh_tests {
    use super::*;

    #[test]
    fn registration_requires_fresh_snapshot() {
        let mut state = RegisteredProjects::default();
        let mut snapshot = fixture_snapshot();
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
        assert!(!state.refresh(fixture_snapshot()));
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
    }

    impl ProjectBinding for FixtureBinding {
        fn snapshot(&mut self) -> ProjectSnapshot {
            fixture_snapshot()
        }

        fn open(&mut self, _: OpenProject) -> OpenOutcome {
            self.calls += 1;
            self.outcome.clone()
        }
    }

    #[test]
    fn selection_requires_matching_confirmation_and_current_snapshot() {
        let mut state = RegisteredProjects::default();
        let snapshot = fixture_snapshot();
        let id = match &snapshot.projects {
            ProjectList::Ready(tiles) => tiles[0].id.clone(),
            _ => unreachable!(),
        };
        assert!(state.refresh(snapshot));
        let mut binding = FixtureBinding {
            outcome: OpenOutcome::Confirmed(ProjectId("different".into())),
            calls: 0,
        };
        assert_eq!(state.open_confirmed(&mut binding, &id), None);
        binding.outcome = OpenOutcome::Rejected;
        assert_eq!(state.open_confirmed(&mut binding, &id), None);
        binding.outcome = OpenOutcome::Confirmed(id.clone());
        assert_eq!(state.open_confirmed(&mut binding, &id), Some(id.clone()));
        state.registration_committed(1);
        assert_eq!(state.open_confirmed(&mut binding, &id), None);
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
        let mut snapshot = fixture_snapshot();
        snapshot.revision = 9;
        assert!(state.refresh_for_connection(old, snapshot.clone()));
        state.disconnect();
        assert!(state.visible().is_empty());
        assert_eq!(state.status(), RegistryStatus::NotConnected);
        let new = state.connection_epoch().unwrap();
        assert_ne!(old, new);
        assert!(!state.refresh_for_connection(old, snapshot));
        assert!(!state.registration_for_connection(old, 99));
        assert!(state.refresh_for_connection(new, fixture_snapshot()));
        assert_eq!(state.visible().len(), 2);
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn newer_unavailable_snapshot_prevents_older_replay() {
        let mut state = RegisteredProjects::default();
        assert!(state.refresh(fixture_snapshot()));
        assert!(!state.refresh(ProjectSnapshot { revision: 3, projects: ProjectList::Unavailable }));
        assert!(!state.refresh(fixture_snapshot()));
        assert!(state.visible().is_empty());
    }

    #[test]
    fn duplicate_and_invalid_metadata_are_rejected() {
        let mut state = RegisteredProjects::default();
        let mut snapshot = fixture_snapshot();
        if let ProjectList::Ready(tiles) = &mut snapshot.projects {
            tiles.push(tiles[0].clone());
        }
        assert!(!state.refresh(snapshot));
        assert_eq!(state.status(), RegistryStatus::InvalidSnapshot);
        let mut snapshot = fixture_snapshot();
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
    fn registered_ids_round_trip_without_fixture_aliases() {
        for id in [1, i64::MAX] {
            assert_eq!(ProjectId::from_registered(id).registered_id(), Some(id));
        }
        for value in ["fixture:lardos", "registered:01", "registered:+1", "registered:", "registered:0", "registered:-1"] {
            assert_eq!(ProjectId(value.into()).registered_id(), None);
        }
    }
}

 /// Presentation projection of the fields supplied by Agent 2's LocalProject.
 /// The integration adapter must extract these from authorized controller replies.
pub(crate) fn registered_tile(id: i64, name: String, status: &str) -> Option<ProjectTile> {
    if id <= 0 || name.is_empty() || name.len() > 120 || name.chars().any(char::is_control) {
        return None;
    }
    let status = match status {
        "Unknown" => "Unknown",
        "Registered" => "Registered",
        "UpToDate" => "Up to date",
        "Behind" => "Behind",
        "Diverged" => "Diverged",
        "Unavailable" => "Unavailable",
        _ => return None,
    };
    Some(ProjectTile {
        id: ProjectId::from_registered(id),
        name,
        scope: "Local repository".into(),
        status: status.into(),
        progress_percent: None,
    })
}

#[cfg(test)]
mod projection_tests {
    use super::*;
    #[test]
    fn registered_projection_preserves_identity_and_status() {
        let tile = registered_tile(42, "LardOS".into(), "UpToDate").unwrap();
        assert_eq!(tile.id.registered_id(), Some(42));
        assert_eq!(tile.status, "Up to date");
        assert_eq!(tile.progress_percent, None);
        assert!(registered_tile(0, "LardOS".into(), "Registered").is_none());
        assert!(registered_tile(42, "LardOS".into(), "unexpected").is_none());
    }
}


/// Project only a complete, controller-versioned registry response.
/// Partial pages must never be presented as a complete registry.
pub(crate) fn registered_snapshot(
    revision: u64,
    complete: bool,
    mut records: Vec<(i64, String, String)>,
) -> ProjectSnapshot {
    let unavailable = || ProjectSnapshot { revision, projects: ProjectList::Unavailable };
    let invalid = || ProjectSnapshot { revision, projects: ProjectList::Invalid };
    if records.len() > 256 || revision > i64::MAX as u64 {
        return invalid();
    }
    // Bound decoded metadata independently of transport framing.
    let payload = records.iter().try_fold(0usize, |total, (_, name, status)| {
        total.checked_add(8)?.checked_add(name.len())?.checked_add(status.len())
    });
    if payload.map_or(true, |bytes| bytes > 40 * 1024) {
        return invalid();
    }
    if !complete {
        return unavailable();
    }
    let mut ids = std::collections::HashSet::new();
    let mut tiles = Vec::with_capacity(records.len());
    records.sort_unstable_by_key(|record| record.0);
    for (id, name, status) in records {
        if !ids.insert(id) {
            return invalid();
        }
        let Some(tile) = registered_tile(id, name, &status) else {
            return invalid();
        };
        tiles.push(tile);
    }
    ProjectSnapshot { revision, projects: ProjectList::Ready(tiles) }
}

#[cfg(test)]
mod malformed_registry_tests {
    use super::*;
    #[test]
    fn malformed_newer_response_does_not_poison_revision_floor() {
        let mut state = RegisteredProjects::default();
        assert!(state.refresh(registered_snapshot(1, true, vec![])));
        assert!(!state.refresh(registered_snapshot(99, true, vec![(0, "bad".into(), "Registered".into())])));
        assert_eq!(state.status(), RegistryStatus::InvalidSnapshot);
        assert!(state.refresh(registered_snapshot(2, true, vec![(1, "valid".into(), "Registered".into())])));
        assert_eq!(state.visible().len(), 1);
    }
}

#[cfg(test)]
mod registry_order_tests {
    use super::*;
    #[test]
    fn equivalent_registry_records_have_canonical_numeric_order() {
        let a = (10, "ten".into(), "Registered".into());
        let b = (2, "two".into(), "Registered".into());
        let first = registered_snapshot(1, true, vec![a.clone(), b.clone()]);
        let second = registered_snapshot(1, true, vec![b, a]);
        assert_eq!(first, second);
        let mut state = RegisteredProjects::default();
        assert!(state.refresh(first));
        assert!(state.refresh(second));
        assert_eq!(state.visible()[0].id.registered_id(), Some(2));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectionTicket {
    epoch: u64,
    sequence: u64,
    request: OpenProject,
}

impl SelectionTicket {
    /// Correlation metadata only; controller must independently authorize selection.
    pub(crate) fn controller_request(&self) -> Option<(u64, u64, u64, i64)> {
        Some((self.epoch, self.sequence, self.request.observed_revision, self.request.id.registered_id()?))
    }
}

impl RegisteredProjects {
    pub(crate) fn begin_selection(&mut self, id: &ProjectId) -> Option<SelectionTicket> {
        self.pending_selection = None;
        if !self.available || id.registered_id().is_none() { return None; }
        let epoch = self.connection_epoch()?;
        let request = self.latest.as_ref()?.request_open(id)?;
        self.selection_sequence = self.selection_sequence.checked_add(1)?;
        let ticket = SelectionTicket { epoch, sequence: self.selection_sequence, request };
        self.pending_selection = Some(ticket.clone());
        Some(ticket)
    }

    pub(crate) fn cancel_selection(&mut self) {
        self.pending_selection = None;
    }

    pub(crate) fn finish_selection(&mut self, ticket: &SelectionTicket, outcome: OpenOutcome) -> Option<ProjectId> {
        if self.pending_selection.as_ref() != Some(ticket) { return None; }
        self.pending_selection = None;
        if !self.available || self.connection_epoch() != Some(ticket.epoch)
            || self.latest.as_ref()?.revision != ticket.request.observed_revision { return None; }
        match outcome {
            OpenOutcome::Confirmed(id) if id == ticket.request.id => Some(id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod pending_selection_tests {
    use super::*;
    #[test]
    fn stale_and_cancelled_confirmations_cannot_navigate() {
        let mut state = RegisteredProjects::default();
        let id = ProjectId::from_registered(1);
        assert!(state.refresh(registered_snapshot(1, true, vec![(1,"repo".into(),"Registered".into())])));
        let old = state.begin_selection(&id).unwrap();
        let current = state.begin_selection(&id).unwrap();
        assert_eq!(state.finish_selection(&old, OpenOutcome::Confirmed(id.clone())), None);
        assert_eq!(state.finish_selection(&current, OpenOutcome::Confirmed(id.clone())), Some(id.clone()));
        let cancelled = state.begin_selection(&id).unwrap();
        state.cancel_selection();
        assert_eq!(state.finish_selection(&cancelled, OpenOutcome::Confirmed(id.clone())), None);
        let disconnected = state.begin_selection(&id).unwrap();
        state.disconnect();
        assert_eq!(state.finish_selection(&disconnected, OpenOutcome::Confirmed(id)), None);
    }
}

#[cfg(test)]
mod selection_revision_tests {
    use super::*;
    #[test]
    fn registry_update_revokes_pending_selection() {
        let mut state = RegisteredProjects::default();
        let id = ProjectId::from_registered(7);
        assert!(state.refresh(registered_snapshot(1,true,vec![(7,"repo".into(),"Registered".into())])));
        let ticket = state.begin_selection(&id).unwrap();
        assert_eq!(ticket.controller_request(), Some((0,1,1,7)));
        assert!(state.refresh(registered_snapshot(2,true,vec![(7,"repo".into(),"Behind".into())])));
        assert_eq!(state.finish_selection(&ticket,OpenOutcome::Confirmed(id)),None);
    }
}

#[cfg(test)]
mod registry_transport_tests {
    use super::*;
    #[test]
    fn incomplete_registry_never_exposes_partial_records() {
        let snapshot = registered_snapshot(2,false,vec![(1,"repo".into(),"Registered".into())]);
        assert_eq!(snapshot.projects, ProjectList::Unavailable);
    }
    #[test]
    fn oversized_decoded_payload_is_invalid() {
        let snapshot = registered_snapshot(2,true,vec![(1,"x".repeat(41*1024),"Registered".into())]);
        assert_eq!(snapshot.projects, ProjectList::Invalid);
    }
}

/// Candidate assembly for a single correlated registry response.
/// Transport must authenticate the sender and bound frames before decoding.
#[derive(Debug)]
pub(crate) struct RegistryAssembly {
    epoch: u64,
    request: u64,
    revision: u64,
    records: Vec<(i64, String, String)>,
    bytes: usize,
    closed: bool,
}

impl RegistryAssembly {
    pub(crate) fn new(epoch: u64, request: u64, revision: u64) -> Option<Self> {
        if request == 0 || revision > i64::MAX as u64 { return None; }
        Some(Self { epoch, request, revision, records: Vec::new(), bytes: 0, closed: false })
    }

    pub(crate) fn push(&mut self, epoch: u64, request: u64, revision: u64,
        offset: usize, records: Vec<(i64, String, String)>, last: bool)
        -> Result<Option<ProjectSnapshot>, ()> {
        if self.closed { return Err(()); }
        self.closed = true;
        if (epoch, request, revision) != (self.epoch, self.request, self.revision)
            || offset != self.records.len() || records.len() > 64
            || (!last && records.is_empty())
            || self.records.len() + records.len() > 256 { return Err(()); }
        for (id, name, status) in &records {
            if registered_tile(*id, name.clone(), status).is_none() { return Err(()); }
            self.bytes = self.bytes.checked_add(8).and_then(|n| n.checked_add(name.len()))
                .and_then(|n| n.checked_add(status.len())).ok_or(())?;
            if self.bytes > 40 * 1024 { return Err(()); }
        }
        self.records.extend(records);
        if last {
            let snapshot = registered_snapshot(self.revision, true, std::mem::take(&mut self.records));
            if !matches!(&snapshot.projects, ProjectList::Ready(_)) { return Err(()); }
            Ok(Some(snapshot))
        } else {
            self.closed = false;
            Ok(None)
        }
    }
}

#[cfg(test)]
mod assembly_tests {
    use super::*;
    #[test]
    fn assembly_rejects_mixed_revisions_and_never_publishes_partial_data() {
        let mut a = RegistryAssembly::new(1,2,3).unwrap();
        assert_eq!(a.push(1,2,3,0,vec![(1,"one".into(),"Registered".into())],false),Ok(None));
        assert!(a.push(1,2,4,1,vec![],true).is_err());
        assert!(a.push(1,2,3,1,vec![],true).is_err());
    }
    #[test]
    fn complete_assembly_is_single_use() {
        let mut a = RegistryAssembly::new(1,2,3).unwrap();
        assert_eq!(a.push(1,2,3,0,vec![(1,"one".into(),"Registered".into())],false),Ok(None));
        assert!(matches!(a.push(1,2,3,1,vec![],true),Ok(Some(_))));
        assert!(a.push(1,2,3,0,vec![],true).is_err());
    }
}

impl RegisteredProjects {
    pub(crate) fn begin_registry_assembly(&mut self, revision: u64) -> Option<(u64,u64)> {
        self.assembly = None;
        self.pending_selection = None;
        self.available = false;
        self.status = RegistryStatus::RefreshPending;
        if revision < self.required_revision { return None; }
        let epoch = self.connection_epoch()?;
        self.refresh_sequence = self.refresh_sequence.checked_add(1)?;
        self.assembly = Some(RegistryAssembly::new(epoch,self.refresh_sequence,revision)?);
        Some((epoch,self.refresh_sequence))
    }

    pub(crate) fn registry_chunk(&mut self, epoch:u64, request:u64, revision:u64,
        offset:usize, records:Vec<(i64,String,String)>, last:bool) -> bool {
        if self.connection_epoch() != Some(epoch) { return false; }
        let Some(assembly) = self.assembly.as_mut() else { return false; };
        if assembly.request != request { return false; }
        match assembly.push(epoch,request,revision,offset,records,last) {
            Ok(None) => true,
            Ok(Some(snapshot)) => { self.assembly = None; self.refresh(snapshot) }
            Err(()) => {
                self.assembly = None;
                self.available = false;
                self.status = RegistryStatus::InvalidSnapshot;
                false
            }
        }
    }
}

#[cfg(test)]
mod assembly_lifecycle_tests {
    use super::*;
    #[test]
    fn disconnect_and_new_refresh_discard_partial_assembly() {
        let mut state = RegisteredProjects::default();
        let (epoch,old) = state.begin_registry_assembly(1).unwrap();
        assert!(state.registry_chunk(epoch,old,1,0,vec![(1,"one".into(),"Registered".into())],false));
        assert!(state.visible().is_empty());
        let (_,new) = state.begin_registry_assembly(2).unwrap();
        assert!(!state.registry_chunk(epoch,old,1,1,vec![],true));
        assert!(state.registry_chunk(epoch,new,2,0,vec![],true));
        assert_eq!(state.status(),RegistryStatus::Empty);
        let (epoch,request) = state.begin_registry_assembly(3).unwrap();
        state.disconnect();
        assert!(!state.registry_chunk(epoch,request,3,0,vec![],true));
    }
}


/// Fixture adapter for projected controller metadata, never repository paths.
/// Encoded IPC frame limits must be enforced separately by the transport.
pub(crate) fn registry_chunks(
    revision: u64, mut records: Vec<(i64, String, String)>,
) -> Result<Vec<Vec<(i64, String, String)>>, ()> {
    let snapshot = registered_snapshot(revision, true, records.clone());
    if !matches!(snapshot.projects, ProjectList::Ready(_)) { return Err(()); }
    records.sort_by_key(|record| record.0);
    if records.is_empty() { return Ok(vec![Vec::new()]); }
    Ok(records.chunks(32).map(|chunk| chunk.to_vec()).collect())
}

#[cfg(test)]
mod registry_chunk_projection_tests {
    use super::*;
    #[test]
    fn projection_is_sorted_bounded_and_complete() {
        let records = (1..=65).rev().map(|id| (id, format!("repo-{id}"), "Registered".into())).collect();
        let chunks = registry_chunks(1, records).unwrap();
        assert_eq!(chunks.iter().map(Vec::len).collect::<Vec<_>>(), vec![32,32,1]);
        assert_eq!(chunks.into_iter().flatten().map(|r| r.0).collect::<Vec<_>>(), (1..=65).collect::<Vec<_>>());
        assert_eq!(registry_chunks(1, vec![]).unwrap().len(), 1);
    }
    #[test]
    fn invalid_projection_is_not_chunked() {
        assert!(registry_chunks(1, vec![(0,"repo".into(),"Registered".into())]).is_err());
    }
}
