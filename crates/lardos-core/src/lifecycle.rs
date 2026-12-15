//! Pure controller lifecycle model. No external effects or authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Initializing,
    Operational,
    LimitedMaintenance,
    Gaming,
    Paused,
    EmergencyStopped,
    SecurityLockdown,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    InitializationComplete,
    CloudUnavailable,
    CloudRestored,
    GamingStarted,
    Pause,
    EmergencyStop,
    SecurityIncident,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition {
    pub from: Mode,
    pub event: Event,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lifecycle {
    mode: Mode,
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl Lifecycle {
    pub const fn new() -> Self {
        Self {
            mode: Mode::Initializing,
        }
    }

    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Internal synthetic transition only. No event can grant execution authority.
    /// Recovery/resume and durable latches are intentionally deferred.
    pub fn transition(&mut self, event: Event) -> Result<Mode, InvalidTransition> {
        use Event as E;
        use Mode as M;

        let next = match (self.mode, event) {
            (M::Shutdown, E::Shutdown) => M::Shutdown,
            (M::Shutdown, _) => return Err(self.invalid(event)),
            (M::SecurityLockdown, E::SecurityIncident | E::EmergencyStop) => M::SecurityLockdown,
            (M::SecurityLockdown, E::Shutdown) => M::Shutdown,
            (M::SecurityLockdown, _) => return Err(self.invalid(event)),
            (_, E::SecurityIncident) => M::SecurityLockdown,
            (_, E::EmergencyStop) => M::EmergencyStopped,
            (_, E::Shutdown) => M::Shutdown,
            (M::Initializing, E::InitializationComplete) => M::Operational,
            (M::Operational, E::CloudUnavailable) => M::LimitedMaintenance,
            (M::LimitedMaintenance, E::CloudRestored) => M::Operational,
            (M::Operational | M::LimitedMaintenance, E::GamingStarted) => M::Gaming,
            (M::Operational | M::LimitedMaintenance | M::Gaming, E::Pause) => M::Paused,
            _ => return Err(self.invalid(event)),
        };
        self.mode = next;
        Ok(next)
    }

    fn invalid(&self, event: Event) -> InvalidTransition {
        InvalidTransition {
            from: self.mode,
            event,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Lifecycle, Mode};

    fn operational() -> Lifecycle {
        let mut state = Lifecycle::new();
        state.transition(Event::InitializationComplete).unwrap();
        state
    }

    #[test]
    fn initialization_and_cloud_transitions() {
        let mut state = Lifecycle::new();
        assert_eq!(state.mode(), Mode::Initializing);
        assert!(state.transition(Event::CloudRestored).is_err());
        assert_eq!(
            state.transition(Event::InitializationComplete),
            Ok(Mode::Operational)
        );
        assert_eq!(
            state.transition(Event::CloudUnavailable),
            Ok(Mode::LimitedMaintenance)
        );
        assert_eq!(
            state.transition(Event::CloudRestored),
            Ok(Mode::Operational)
        );
    }

    #[test]
    fn gaming_and_pause_do_not_automatically_resume() {
        let mut state = operational();
        assert_eq!(state.transition(Event::GamingStarted), Ok(Mode::Gaming));
        assert!(state.transition(Event::CloudRestored).is_err());
        assert_eq!(state.transition(Event::Pause), Ok(Mode::Paused));
        assert!(state.transition(Event::InitializationComplete).is_err());
        assert_eq!(state.mode(), Mode::Paused);
    }

    #[test]
    fn stop_rejects_ordinary_events() {
        let mut state = operational();
        assert_eq!(
            state.transition(Event::EmergencyStop),
            Ok(Mode::EmergencyStopped)
        );
        for event in [
            Event::InitializationComplete,
            Event::CloudRestored,
            Event::CloudUnavailable,
            Event::GamingStarted,
            Event::Pause,
        ] {
            assert!(state.transition(event).is_err());
            assert_eq!(state.mode(), Mode::EmergencyStopped);
        }
    }

    #[test]
    fn incident_takes_precedence_over_stop() {
        let mut state = operational();
        state.transition(Event::EmergencyStop).unwrap();
        assert_eq!(
            state.transition(Event::SecurityIncident),
            Ok(Mode::SecurityLockdown)
        );
        assert_eq!(
            state.transition(Event::EmergencyStop),
            Ok(Mode::SecurityLockdown)
        );
        assert!(state.transition(Event::CloudRestored).is_err());
    }

    #[test]
    fn shutdown_is_terminal() {
        let mut state = operational();
        assert_eq!(state.transition(Event::Shutdown), Ok(Mode::Shutdown));
        assert!(state.transition(Event::InitializationComplete).is_err());
        assert!(state.transition(Event::SecurityIncident).is_err());
        assert_eq!(state.transition(Event::Shutdown), Ok(Mode::Shutdown));
    }
}
