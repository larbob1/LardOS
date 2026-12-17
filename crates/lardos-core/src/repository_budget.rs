//! Controller-owned accounting for candidate repository jobs; not OS enforcement.
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepositoryBudget {
    pub wall_time: Duration,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub entries: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetError { Invalid, Expired, Cancelled, Exhausted, CleanupUnconfirmed }

pub struct RepositoryJob {
    deadline: Instant,
    remaining: RepositoryBudget,
    cancelled: bool,
    cleanup_required: bool,
}

impl RepositoryJob {
    pub fn new(budget: RepositoryBudget, now: Instant) -> Result<Self, BudgetError> {
        if budget.wall_time.is_zero() || budget.input_bytes == 0
            || budget.output_bytes == 0 || budget.entries == 0 {
            return Err(BudgetError::Invalid);
        }
        let deadline = now.checked_add(budget.wall_time).ok_or(BudgetError::Invalid)?;
        Ok(Self { deadline, remaining: budget, cancelled: false, cleanup_required: false })
    }

    pub fn check(&self, now: Instant) -> Result<(), BudgetError> {
        if self.cancelled { return Err(BudgetError::Cancelled); }
        if now >= self.deadline { return Err(BudgetError::Expired); }
        Ok(())
    }

    /// Charge all dimensions atomically before accepting more work.
    pub fn charge(&mut self, now: Instant, input: u64, output: u64, entries: u64)
        -> Result<(), BudgetError> {
        self.check(now)?;
        let next = (self.remaining.input_bytes.checked_sub(input),
            self.remaining.output_bytes.checked_sub(output),
            self.remaining.entries.checked_sub(entries));
        match next {
            (Some(i), Some(o), Some(e)) => {
                self.remaining.input_bytes = i;
                self.remaining.output_bytes = o;
                self.remaining.entries = e;
                Ok(())
            }
            _ => { self.cancel(); Err(BudgetError::Exhausted) }
        }
    }

    pub fn cancel(&mut self) { self.cancelled = true; }

    /// Call before dispatching a controller-owned child. No second child
    /// until cleanup is independently confirmed by the controller.
    pub fn mark_child_pending(&mut self, now: Instant) -> Result<(), BudgetError> {
        self.check(now)?;
        if self.cleanup_required { return Err(BudgetError::CleanupUnconfirmed); }
        self.cleanup_required = true;
        Ok(())
    }

    /// Only the controller may call after verified exit and descendant cleanup.
    /// This method does not itself establish that evidence.
    pub fn confirm_cleanup(&mut self) { self.cleanup_required = false; }

    pub fn may_publish(&self, now: Instant) -> Result<(), BudgetError> {
        self.check(now)?;
        if self.cleanup_required { return Err(BudgetError::CleanupUnconfirmed); }
        Ok(())
    }
}

/// Candidate inventory accounting only. Construction is not authorization.
/// Controller must bind this job to an independently approved project snapshot.
pub struct InventoryBudget {
    job: RepositoryJob,
    directories_remaining: u16,
}

impl InventoryBudget {
    pub fn new(now: Instant) -> Result<Self, BudgetError> {
        let expires = now.checked_add(Duration::from_secs(30)).ok_or(BudgetError::Invalid)?;
        Self::until(now, expires)
    }

    /// Never extend the controller's original approval deadline.
    pub fn until(now: Instant, expires: Instant) -> Result<Self, BudgetError> {
        let wall_time = expires.checked_duration_since(now).ok_or(BudgetError::Expired)?
            .min(Duration::from_secs(30));
        Ok(Self {
            job: RepositoryJob::new(RepositoryBudget {
                wall_time,
                input_bytes: 1024 * 1024,
                output_bytes: 1024 * 1024,
                entries: 4096,
            }, now)?,
            directories_remaining: 256,
        })
    }

    /// Reserve a directory operation before I/O, including failed attempts.
    pub fn reserve_directory(&mut self, now: Instant, depth: usize, path_bytes: u64)
        -> Result<(), BudgetError> {
        self.job.check(now)?;
        if depth > 16 || self.directories_remaining == 0 {
            self.job.cancel();
            return Err(BudgetError::Exhausted);
        }
        self.job.charge(now, path_bytes, 0, 0)?;
        self.directories_remaining -= 1;
        Ok(())
    }

    /// Remaining output ceilings for the next bounded reader call.
    pub fn output_limits(&self, now: Instant) -> Result<(u64, u64), BudgetError> {
        self.job.check(now)?;
        Ok((self.job.remaining.output_bytes.min(16384), self.job.remaining.entries.min(256)))
    }

    pub fn charge_results(&mut self, now: Instant, bytes: u64, entries: u64)
        -> Result<(), BudgetError> {
        self.job.charge(now, 0, bytes, entries)
    }

    pub fn cancel(&mut self) { self.job.cancel(); }

    pub fn may_publish(&self, now: Instant) -> Result<(), BudgetError> {
        self.job.may_publish(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn job(now: Instant) -> RepositoryJob {
        RepositoryJob::new(RepositoryBudget { wall_time: Duration::from_secs(2),
            input_bytes: 10, output_bytes: 10, entries: 2 }, now).unwrap()
    }
    #[test]
    fn inventory_cannot_extend_original_approval() {
        let now = Instant::now();
        let expires = now + Duration::from_secs(1);
        let inventory = InventoryBudget::until(now, expires).unwrap();
        assert_eq!(inventory.may_publish(expires), Err(BudgetError::Expired));
        assert!(InventoryBudget::until(expires, now).is_err());
    }
    #[test]
    fn inventory_directory_exhaustion_is_terminal() {
        let now = Instant::now();
        let mut inventory = InventoryBudget::new(now).unwrap();
        for _ in 0..256 {
            assert_eq!(inventory.reserve_directory(now, 1, 10), Ok(()));
        }
        assert_eq!(inventory.reserve_directory(now, 1, 10), Err(BudgetError::Exhausted));
        assert_eq!(inventory.may_publish(now), Err(BudgetError::Cancelled));
    }

    #[test]
    fn inventory_depth_and_results_are_bounded() {
        let now = Instant::now();
        let mut inventory = InventoryBudget::new(now).unwrap();
        assert_eq!(inventory.reserve_directory(now, 17, 1), Err(BudgetError::Exhausted));
        let mut inventory = InventoryBudget::new(now).unwrap();
        assert_eq!(inventory.charge_results(now, 10, 4096), Ok(()));
        assert_eq!(inventory.charge_results(now, 1, 1), Err(BudgetError::Exhausted));
        assert_eq!(inventory.may_publish(now), Err(BudgetError::Cancelled));
    }

    #[test]
    fn cumulative_budget_failure_is_terminal() {
        let now = Instant::now();
        let mut j = job(now);
        assert_eq!(j.charge(now, 5, 5, 1), Ok(()));
        assert_eq!(j.charge(now, 6, 0, 0), Err(BudgetError::Exhausted));
        assert_eq!(j.may_publish(now), Err(BudgetError::Cancelled));
    }
    #[test]
    fn every_budget_dimension_is_cumulative_and_terminal() {
        let now = Instant::now();
        for (input, output, entries) in [(11, 0, 0), (0, 11, 0), (0, 0, 3)] {
            let mut j = job(now);
            assert_eq!(j.charge(now, input, output, entries), Err(BudgetError::Exhausted));
            assert_eq!(j.charge(now, 0, 0, 0), Err(BudgetError::Cancelled));
        }
        let mut j = job(now);
        assert_eq!(j.charge(now, 10, 10, 2), Ok(()));
        assert_eq!(j.charge(now, 0, 1, 0), Err(BudgetError::Exhausted));
    }

    #[test]
    fn cleanup_and_deadline_gate_publication() {
        let now = Instant::now();
        let mut j = job(now);
        j.mark_child_pending(now).unwrap();
        assert_eq!(j.may_publish(now), Err(BudgetError::CleanupUnconfirmed));
        j.confirm_cleanup();
        assert_eq!(j.may_publish(now), Ok(()));
        assert_eq!(j.may_publish(now + Duration::from_secs(2)), Err(BudgetError::Expired));
        j.cancel();
        assert_eq!(j.may_publish(now), Err(BudgetError::Cancelled));
    }
}
