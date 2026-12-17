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
