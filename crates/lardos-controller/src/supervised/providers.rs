//! In-memory contract for two simulated connectors. Roles, time and eligibility
//! facts come from the test harness. No network, account, credential, filesystem
//! or billing API. Neither a successful rehearsal nor a ticket enables a provider.
use super::{repository, state};
use lardos_core::authorization::MockRole;
use std::sync::Arc;

pub(super) fn status() -> &'static str {
    "Cloud disabled. No verified live provider. Automatic coding and review deferred."
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapter {
    Primary,
    Secondary,
}

/// Mutually exclusive synthetic financial evidence. An owner assertion,
/// subscription or budget never substitutes for a verified hard block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Billing {
    Unknown,
    BudgetOnly,
    ChargeCapable,
    PaidFallback,
    TopUp,
    ProviderEnforcedFree,
}

#[derive(Clone, Copy, Debug)]
pub struct Contract {
    pub version: u16,
    pub eligible: bool,
    pub supported_access: bool,
    pub billing: Billing,
    pub remaining: Option<u16>,
    pub valid_until: u64,
}

impl Contract {
    fn permits(&self, now: u64) -> bool {
        self.version == 1
            && self.eligible
            && self.supported_access
            && self.billing == Billing::ProviderEnforcedFree
            && self.remaining.is_some_and(|n| n > 0)
            && now < self.valid_until
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Availability {
    /// Existing local inspection, testing and checkpointing only.
    Maintenance,
    Ready(Adapter),
    Busy,
    Reconcile,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancellation {
    NoWork,
    Requested,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Unknown,
    Cancelled,
    Finished,
}

// Opaque cross-session identity. The only handoff is the fixed synthetic
// task and its pinned input revision. No user-defined prompt or path slots.
#[derive(Clone, Debug)]
pub struct Ticket(Arc<Assignment>);

#[derive(Debug)]
struct Assignment {
    adapter: Adapter,
    job: u64,
    expires: u64,
}

impl Ticket {
    pub fn adapter(&self) -> Adapter {
        self.0.adapter
    }

    pub fn handoff(&self) -> String {
        format!(
            "Addition fixture #{} at {}\n{}",
            self.0.job,
            repository::BASE,
            repository::prompt()
        )
    }
}

#[derive(Default)]
pub struct MockGateway {
    contracts: [Option<Contract>; 2],
    pending: Option<Ticket>,
    revoked: bool,
    stopped: bool,
    last_job: u64,
    clock: u64,
}

const DENIED: &str = "Mock provider request denied";
const STALE: &str = "Stale or unauthorized mock response";

impl MockGateway {
    /// Enrollment is one-shot. Suspension zeroes the remaining allowance,
    /// preventing an update or re-enrollment from silently refilling it.
    pub fn enable(
        &mut self,
        who: MockRole,
        adapter: Adapter,
        contract: Contract,
        now: u64,
    ) -> Result<(), &'static str> {
        self.observe(now);
        if who != MockRole::Owner || self.stopped {
            return Err(DENIED);
        }
        let slot = &mut self.contracts[adapter as usize];
        if slot.is_some() {
            // A change to an enabled connector is a revocation, never an
            // implicit version upgrade or budget increase. An active financial
            // violation closes the entire session, even across connectors.
            if contract.billing != Billing::ProviderEnforcedFree {
                self.stop();
            } else {
                self.suspend(adapter);
            }
            return Err(DENIED);
        }
        if !contract.permits(now) {
            return Err(DENIED);
        }
        *slot = Some(contract);
        Ok(())
    }

    fn observe(&mut self, now: u64) {
        if now < self.clock {
            self.stop();
        }
        self.clock = now;
        if self.pending.as_ref().is_some_and(|t| now >= t.0.expires) {
            self.revoked = true;
        }
    }

    pub fn availability(&mut self, now: u64) -> Availability {
        self.observe(now);
        if self.stopped {
            return Availability::Stopped;
        }
        if self.pending.is_some() {
            return if self.revoked {
                Availability::Reconcile
            } else {
                Availability::Busy
            };
        }
        for adapter in [Adapter::Primary, Adapter::Secondary] {
            if self.contracts[adapter as usize].is_some_and(|c| c.permits(now)) {
                return Availability::Ready(adapter);
            }
        }
        Availability::Maintenance
    }

    pub fn dispatch(&mut self, who: MockRole, job: u64, now: u64) -> Result<Ticket, &'static str> {
        let Availability::Ready(adapter) = self.availability(now) else {
            return Err(DENIED);
        };
        if who != MockRole::Lead || job <= self.last_job {
            return Err(DENIED);
        }
        let contract = self.contracts[adapter as usize].as_mut().ok_or(DENIED)?;
        let expires = contract.valid_until.min(now.saturating_add(60));
        // Reserve before handoff. No refund on timeout or uncertain effects.
        let quota = contract.remaining.as_mut().ok_or(DENIED)?;
        *quota = quota.checked_sub(1).ok_or(DENIED)?;
        let ticket = Ticket(Arc::new(Assignment {
            adapter,
            job,
            expires,
        }));
        self.last_job = job;
        self.revoked = false;
        self.pending = Some(ticket.clone());
        Ok(ticket)
    }

    fn matches(&self, ticket: &Ticket) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(&t.0, &ticket.0))
    }

    /// The checked result remains a proposal. No permission to write, review,
    /// merge or retry is conveyed. Even malformed responses consume the ticket.
    pub fn receive(
        &mut self,
        adapter: Adapter,
        ticket: &Ticket,
        raw: &str,
        now: u64,
    ) -> Result<String, &'static str> {
        self.observe(now);
        if self.stopped || self.revoked || adapter != ticket.adapter() || !self.matches(ticket) {
            return Err(STALE);
        }
        self.pending = None;
        repository::normalize(raw)
    }

    pub fn suspend(&mut self, adapter: Adapter) -> Cancellation {
        if let Some(contract) = &mut self.contracts[adapter as usize] {
            contract.remaining = Some(0);
        }
        if self.pending.as_ref().is_none_or(|t| t.adapter() != adapter) {
            return Cancellation::NoWork;
        }
        self.revoked = true;
        match adapter {
            Adapter::Primary => Cancellation::Requested,
            Adapter::Secondary => Cancellation::Unsupported,
        }
    }

    /// Emergency stop and simulated financial incidents use the same terminal
    /// latch. Reconciliation may clear uncertainty but cannot restart it.
    pub fn stop(&mut self) -> Cancellation {
        self.stopped = true;
        match self.pending.as_ref().map(Ticket::adapter) {
            Some(adapter) => self.suspend(adapter),
            None => Cancellation::NoWork,
        }
    }

    pub fn reconcile(
        &mut self,
        who: MockRole,
        ticket: &Ticket,
        outcome: Outcome,
    ) -> Result<(), &'static str> {
        if who != MockRole::Owner
            || !self.revoked
            || !self.matches(ticket)
            || outcome == Outcome::Unknown
        {
            return Err(DENIED);
        }
        self.pending = None;
        Ok(())
    }
}

fn sample_contract() -> Contract {
    Contract {
        version: 1,
        eligible: true,
        supported_access: true,
        billing: Billing::ProviderEnforcedFree,
        remaining: Some(1),
        valid_until: 60,
    }
}

/// One explicitly selected synthetic rehearsal. The adapter has no input
/// channel for real data. The session, clock and quota are disposable.
pub fn rehearse(id: u64) -> Result<String, &'static str> {
    let mut gateway = MockGateway::default();
    gateway.enable(MockRole::Owner, Adapter::Primary, sample_contract(), 0)?;
    let ticket = gateway.dispatch(MockRole::Lead, id, 0)?;
    gateway.receive(Adapter::Primary, &ticket, state::SAMPLE, 1)
}

#[cfg(test)]
mod tests {
    use super::{Adapter::*, Availability::*, MockRole::*, *};

    #[test]
    fn missing_eligibility_access_financial_proof_or_quota_denies_dispatch() {
        let mut gateway = MockGateway::default();
        let approved = sample_contract();
        assert_eq!(gateway.availability(0), Maintenance);
        assert!(gateway.enable(Worker, Primary, approved, 0).is_err());
        assert!(gateway.enable(Lead, Primary, approved, 0).is_err());
        for billing in [
            Billing::Unknown,
            Billing::BudgetOnly,
            Billing::ChargeCapable,
            Billing::PaidFallback,
            Billing::TopUp,
        ] {
            assert!(gateway
                .enable(
                    Owner,
                    Primary,
                    Contract {
                        billing,
                        ..approved
                    },
                    0
                )
                .is_err());
        }
        for denied in [
            Contract {
                version: 2,
                ..approved
            },
            Contract {
                eligible: false,
                ..approved
            },
            Contract {
                supported_access: false,
                ..approved
            },
            Contract {
                remaining: None,
                ..approved
            },
            Contract {
                remaining: Some(0),
                ..approved
            },
            Contract {
                valid_until: 0,
                ..approved
            },
        ] {
            assert!(gateway.enable(Owner, Primary, denied, 0).is_err());
            assert!(gateway.dispatch(Lead, 1, 0).is_err());
        }
    }

    #[test]
    fn scoped_context_one_use_results_and_no_paid_fallback() {
        let mut gateway = MockGateway::default();
        for adapter in [Primary, Secondary] {
            gateway
                .enable(Owner, adapter, sample_contract(), 0)
                .unwrap();
        }
        assert!(gateway.dispatch(Worker, 1, 0).is_err());
        let first = gateway.dispatch(Lead, 1, 1).unwrap();
        assert_eq!(
            first.handoff(),
            format!(
                "Addition fixture #1 at {}\n{}",
                repository::BASE,
                repository::prompt()
            )
        );
        assert_eq!(gateway.availability(1), Busy);
        assert!(gateway
            .receive(Secondary, &first, state::SAMPLE, 1)
            .is_err());
        assert_eq!(
            gateway.receive(Primary, &first, state::SAMPLE, 1).unwrap(),
            state::SAMPLE
        );
        assert!(gateway.receive(Primary, &first, state::SAMPLE, 1).is_err());
        assert!(gateway.dispatch(Lead, 1, 2).is_err());
        let second = gateway.dispatch(Lead, 2, 2).unwrap();
        assert_eq!(second.adapter(), Secondary);
        let error = gateway
            .receive(Secondary, &second, "synthetic-secret", 3)
            .unwrap_err();
        assert!(!error.contains("synthetic-secret"));
        assert_eq!(gateway.availability(3), Maintenance);
        assert!(gateway
            .enable(Owner, Primary, sample_contract(), 3)
            .is_err());
    }

    #[test]
    fn changed_contract_revokes_in_flight_authority_and_charge_risk_stops_all() {
        for risk in [false, true] {
            let mut gateway = MockGateway::default();
            for adapter in [Primary, Secondary] {
                gateway
                    .enable(Owner, adapter, sample_contract(), 0)
                    .unwrap();
            }
            let ticket = gateway.dispatch(Lead, 1, 0).unwrap();
            let mut updated = sample_contract();
            if risk {
                updated.billing = Billing::ChargeCapable;
            } else {
                updated.version += 1;
            }
            assert!(gateway.enable(Owner, Primary, updated, 2).is_err());
            assert!(gateway.receive(Primary, &ticket, state::SAMPLE, 2).is_err());
            gateway
                .reconcile(Owner, &ticket, Outcome::Finished)
                .unwrap();
            assert_eq!(
                gateway.availability(2),
                if risk { Stopped } else { Ready(Secondary) }
            );
        }
    }

    #[test]
    fn suspension_or_expiry_quarantines_late_results_until_reconciliation() {
        for expire in [false, true] {
            let mut gateway = MockGateway::default();
            gateway
                .enable(Owner, Primary, sample_contract(), 0)
                .unwrap();
            gateway
                .enable(
                    Owner,
                    Secondary,
                    Contract {
                        valid_until: 200,
                        ..sample_contract()
                    },
                    0,
                )
                .unwrap();
            let ticket = gateway.dispatch(Lead, 1, 0).unwrap();
            let now = if expire {
                60
            } else {
                assert_eq!(gateway.suspend(Primary), Cancellation::Requested);
                1
            };
            assert!(gateway
                .receive(Primary, &ticket, state::SAMPLE, now)
                .is_err());
            assert_eq!(gateway.availability(now), Reconcile);
            assert!(gateway.dispatch(Lead, 2, now).is_err());
            assert!(gateway.reconcile(Owner, &ticket, Outcome::Unknown).is_err());
            assert!(gateway
                .reconcile(Worker, &ticket, Outcome::Finished)
                .is_err());
            gateway
                .reconcile(Owner, &ticket, Outcome::Cancelled)
                .unwrap();
            assert_eq!(gateway.availability(now), Ready(Secondary));
            let other = gateway.dispatch(Lead, 2, now).unwrap();
            assert_eq!(gateway.stop(), Cancellation::Unsupported);
            assert!(gateway
                .receive(Secondary, &other, state::SAMPLE, now)
                .is_err());
            gateway.reconcile(Owner, &other, Outcome::Finished).unwrap();
            assert_eq!(gateway.availability(now), Stopped);
        }
    }

    #[test]
    fn cross_session_and_backwards_time_cannot_release_results() {
        let fresh = || {
            let mut gateway = MockGateway::default();
            gateway
                .enable(Owner, Primary, sample_contract(), 1)
                .unwrap();
            let ticket = gateway.dispatch(Lead, 1, 2).unwrap();
            (gateway, ticket)
        };
        let (mut gateway, ticket) = fresh();
        let (_, other) = fresh();
        assert!(gateway.receive(Primary, &other, state::SAMPLE, 2).is_err());
        assert!(gateway.receive(Primary, &ticket, state::SAMPLE, 1).is_err());
        assert_eq!(gateway.availability(2), Stopped);
        assert_eq!(rehearse(42).unwrap(), state::SAMPLE);
        assert!(rehearse(0).is_err());
    }
}
