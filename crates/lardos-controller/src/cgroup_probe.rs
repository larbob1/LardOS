//! Linux cgroup v2 limit observations for the current process only.
//! A finite configured limit is not evidence of an exclusive owned workload,
//! delegated authority, controller-loss cleanup or a production security gate.
use nix::{
    fcntl::{openat, OFlag},
    sys::stat::Mode,
};
use std::{
    fs::File,
    io::{self, Read},
    os::fd::AsRawFd,
};

const CONTROL_LIMIT: u64 = 64 * 1024;
const MOUNT_LIMIT: u64 = 8 * 1024 * 1024;
const CGROUP_ROOT: &str = "/sys/fs/cgroup";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ceiling {
    Unlimited,
    Finite(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CgroupLimits {
    pub cpu_quota_us: Ceiling,
    pub cpu_period_us: u64,
    pub memory_bytes: Ceiling,
    pub tasks: Ceiling,
    pub populated: bool,
}

/// Aggregate accounting for the current cgroup, which may be shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CgroupUsage {
    pub cpu_usage_us: u64,
    pub memory_current_bytes: u64,
    pub tasks_current: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CgroupObservation {
    pub limits: CgroupLimits,
    pub usage: CgroupUsage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceBudget {
    pub cpu_millicores: u32,
    pub memory_bytes: u64,
    pub tasks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitBlocker {
    InvalidBudget,
    Cpu,
    Memory,
    Tasks,
}

impl CgroupLimits {
    /// Compare the observed local configured ceilings with a requested budget.
    /// This is not a reservation, ownership check or execution permission.
    pub fn check_budget(self, budget: ResourceBudget) -> Result<(), LimitBlocker> {
        if budget.cpu_millicores == 0 || budget.memory_bytes == 0 || budget.tasks == 0 {
            return Err(LimitBlocker::InvalidBudget);
        }
        match self.cpu_quota_us {
            Ceiling::Finite(quota)
                if quota > 0
                    && self.cpu_period_us > 0
                    && u128::from(quota) * 1000
                        <= u128::from(self.cpu_period_us) * u128::from(budget.cpu_millicores) => {}
            _ => return Err(LimitBlocker::Cpu),
        }
        match self.memory_bytes {
            Ceiling::Finite(bytes) if bytes <= budget.memory_bytes => {}
            _ => return Err(LimitBlocker::Memory),
        }
        match self.tasks {
            Ceiling::Finite(tasks) if tasks > 0 && tasks <= budget.tasks => {}
            _ => return Err(LimitBlocker::Tasks),
        }
        Ok(())
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid cgroup v2 evidence")
}

fn read_bounded(file: File, limit: u64) -> io::Result<String> {
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit || !bytes.ends_with(b"\n") {
        return Err(invalid());
    }
    String::from_utf8(bytes).map_err(|_| invalid())
}

fn read_proc(path: &str, limit: u64) -> io::Result<String> {
    read_bounded(File::open(path)?, limit)
}

fn number(value: &str) -> io::Result<u64> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid());
    }
    value.parse().map_err(|_| invalid())
}

fn ceiling(value: &str) -> io::Result<Ceiling> {
    if value == "max" {
        Ok(Ceiling::Unlimited)
    } else {
        number(value).map(Ceiling::Finite)
    }
}

fn parse_cpu(value: &str) -> io::Result<(Ceiling, u64)> {
    let mut fields = value.split_whitespace();
    let quota = ceiling(fields.next().ok_or_else(invalid)?)?;
    let period = number(fields.next().ok_or_else(invalid)?)?;
    if period == 0 || quota == Ceiling::Finite(0) || fields.next().is_some() {
        return Err(invalid());
    }
    Ok((quota, period))
}

fn cpu_usage(stat: &str) -> io::Result<u64> {
    let mut values = stat
        .lines()
        .filter_map(|line| line.strip_prefix("usage_usec "));
    let usage = number(values.next().ok_or_else(invalid)?)?;
    if values.next().is_some() {
        return Err(invalid());
    }
    Ok(usage)
}

fn populated(events: &str) -> io::Result<bool> {
    let mut values = events.lines().filter_map(|line| line.strip_prefix("populated "));
    let result = match values.next() {
        Some("0") => false,
        Some("1") => true,
        _ => return Err(invalid()),
    };
    if values.next().is_some() {
        return Err(invalid());
    }
    Ok(result)
}

/// Only a single unified hierarchy is supported. Reject traversal, ambiguous
/// paths and hybrid layouts instead of guessing their mapping to the mount.
fn membership(value: &str) -> io::Result<&str> {
    let mut rows = value.lines();
    let path = rows
        .next()
        .and_then(|line| line.strip_prefix("0::"))
        .ok_or_else(invalid)?;
    if rows.next().is_some() || !path.starts_with('/') {
        return Err(invalid());
    }
    if path != "/"
        && path[1..]
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid());
    }
    Ok(path)
}

fn mount_id(directory: &File) -> io::Result<u64> {
    let info = read_proc(
        &format!("/proc/self/fdinfo/{}", directory.as_raw_fd()),
        CONTROL_LIMIT,
    )?;
    let mut values = info.lines().filter_map(|line| line.strip_prefix("mnt_id:"));
    let id = number(values.next().ok_or_else(invalid)?.trim())?;
    if id == 0 || values.next().is_some() {
        return Err(invalid());
    }
    Ok(id)
}

fn require_root_mount(mounts: &str, id: u64) -> io::Result<()> {
    let prefix = format!("{id} ");
    let mut rows = mounts.lines().filter(|line| line.starts_with(&prefix));
    let row = rows.next().ok_or_else(invalid)?;
    if rows.next().is_some() {
        return Err(invalid());
    }
    let (left, right) = row.split_once(" - ").ok_or_else(invalid)?;
    let fields: Vec<_> = left.split_whitespace().collect();
    if fields.len() < 6
        || fields[3] != "/"
        || fields[4] != CGROUP_ROOT
        || right.split_whitespace().next() != Some("cgroup2")
    {
        return Err(invalid());
    }
    Ok(())
}

fn open_relative(directory: &File, name: &str, flags: OFlag) -> io::Result<File> {
    let fd = openat(
        directory,
        name,
        flags | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| io::Error::from_raw_os_error(error as i32))?;
    Ok(File::from(fd))
}

fn read_control(directory: &File, name: &str, id: u64) -> io::Result<String> {
    let file = open_relative(directory, name, OFlag::O_RDONLY | OFlag::O_NONBLOCK)?;
    if !file.metadata()?.is_file() || mount_id(&file)? != id {
        return Err(invalid());
    }
    read_bounded(file, CONTROL_LIMIT)
}

fn contains_pid(value: &str, pid: u32) -> io::Result<bool> {
    let mut found = false;
    for line in value.lines() {
        let entry = number(line)?;
        if entry == 0 {
            return Err(invalid());
        }
        found |= entry == u64::from(pid);
    }
    Ok(found)
}

/// Observe the current process's own unified cgroup through pinned
/// descriptors. No cgroup is created, modified, joined or signaled.
pub fn observe_self() -> io::Result<CgroupObservation> {
    let before = read_proc("/proc/self/cgroup", CONTROL_LIMIT)?;
    let path = membership(&before)?;
    let mut directory = File::open(CGROUP_ROOT)?;
    if !directory.metadata()?.is_dir() {
        return Err(invalid());
    }
    let id = mount_id(&directory)?;
    require_root_mount(&read_proc("/proc/self/mountinfo", MOUNT_LIMIT)?, id)?;
    if path != "/" {
        for part in path[1..].split('/') {
            directory = open_relative(&directory, part, OFlag::O_RDONLY | OFlag::O_DIRECTORY)?;
            if mount_id(&directory)? != id {
                return Err(invalid());
            }
        }
    }
    let pid = std::process::id();
    if !contains_pid(&read_control(&directory, "cgroup.procs", id)?, pid)? {
        return Err(invalid());
    }
    let (cpu_quota_us, cpu_period_us) = parse_cpu(&read_control(&directory, "cpu.max", id)?)?;
    let memory_bytes = ceiling(read_control(&directory, "memory.max", id)?.trim())?;
    let tasks = ceiling(read_control(&directory, "pids.max", id)?.trim())?;
    let populated = populated(&read_control(&directory, "cgroup.events", id)?)?;
    let usage = CgroupUsage {
        cpu_usage_us: cpu_usage(&read_control(&directory, "cpu.stat", id)?)?,
        memory_current_bytes: number(read_control(&directory, "memory.current", id)?.trim())?,
        tasks_current: number(read_control(&directory, "pids.current", id)?.trim())?,
    };
    if !populated
        || usage.tasks_current == 0
        || !contains_pid(&read_control(&directory, "cgroup.procs", id)?, pid)?
        || read_proc("/proc/self/cgroup", CONTROL_LIMIT)? != before
    {
        return Err(invalid());
    }
    Ok(CgroupObservation {
        limits: CgroupLimits {
            cpu_quota_us,
            cpu_period_us,
            memory_bytes,
            tasks,
            populated,
        },
        usage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_finite_and_unlimited_cpu_and_other_limits() {
        assert_eq!(
            parse_cpu("max 100000\n").unwrap(),
            (Ceiling::Unlimited, 100000)
        );
        assert_eq!(
            parse_cpu("25000 100000\n").unwrap(),
            (Ceiling::Finite(25000), 100000)
        );
        assert_eq!(ceiling("max").unwrap(), Ceiling::Unlimited);
        assert_eq!(ceiling("1024").unwrap(), Ceiling::Finite(1024));
        for bad in ["0 100000", "1 0", "max", "1 2 3", "-1 2"] {
            assert!(parse_cpu(bad).is_err());
        }
        assert!(ceiling("18446744073709551616").is_err());
    }

    #[test]
    fn checks_exact_cpu_ratio_and_finite_budget() {
        let limits = CgroupLimits {
            cpu_quota_us: Ceiling::Finite(50001),
            cpu_period_us: 100000,
            memory_bytes: Ceiling::Finite(1024),
            tasks: Ceiling::Finite(8),
            populated: true,
        };
        let budget = ResourceBudget {
            cpu_millicores: 500,
            memory_bytes: 1024,
            tasks: 8,
        };
        assert_eq!(limits.check_budget(budget), Err(LimitBlocker::Cpu));
        let limits = CgroupLimits {
            cpu_quota_us: Ceiling::Finite(50000),
            ..limits
        };
        assert_eq!(limits.check_budget(budget), Ok(()));
        assert_eq!(
            CgroupLimits {
                memory_bytes: Ceiling::Unlimited,
                ..limits
            }
            .check_budget(budget),
            Err(LimitBlocker::Memory)
        );
        assert_eq!(
            CgroupLimits {
                tasks: Ceiling::Finite(9),
                ..limits
            }
            .check_budget(budget),
            Err(LimitBlocker::Tasks)
        );
        assert_eq!(
            limits.check_budget(ResourceBudget {
                tasks: 0,
                ..budget
            }),
            Err(LimitBlocker::InvalidBudget)
        );
    }

    #[test]
    fn reads_aggregate_cpu_usage_and_rejects_ambiguous_counters() {
        assert_eq!(
            cpu_usage("usage_usec 42\nuser_usec 20\nsystem_usec 22\n").unwrap(),
            42
        );
        for bad in [
            "user_usec 20\n",
            "usage_usec 1\nusage_usec 2\n",
            "usage_usec -1\n",
            "usage_usec 18446744073709551616\n",
        ] {
            assert!(cpu_usage(bad).is_err());
        }
    }

    #[test]
    fn rejects_ambiguous_or_traversing_membership() {
        assert_eq!(membership("0::/\n").unwrap(), "/");
        assert_eq!(
            membership("0::/user.slice/task.scope\n").unwrap(),
            "/user.slice/task.scope"
        );
        for bad in [
            "0::relative\n",
            "0::/../x\n",
            "0::/a//b\n",
            "0::/a/.\n",
            "0::/a\n1:cpu:/a\n",
        ] {
            assert!(membership(bad).is_err());
        }
    }

    #[test]
    fn requires_exact_cgroup2_mount_and_population_evidence() {
        let row = "42 1 0:9 / /sys/fs/cgroup ro - cgroup2 cgroup rw\n";
        assert!(require_root_mount(row, 42).is_ok());
        assert!(require_root_mount(row, 43).is_err());
        assert!(require_root_mount(&format!("{row}{row}"), 42).is_err());
        assert!(require_root_mount(&row.replace("cgroup2", "tmpfs"), 42).is_err());
        assert!(require_root_mount(&row.replace("0:9 / ", "0:9 /other "), 42).is_err());
        assert!(populated("populated 1\nfrozen 0\n").unwrap());
        assert!(!populated("populated 0\n").unwrap());
        assert!(populated("populated 0\npopulated 1\n").is_err());
        assert!(contains_pid("1\n42\n", 42).unwrap());
        assert!(!contains_pid("1\n43\n", 42).unwrap());
        assert!(contains_pid("0\n42\n", 42).is_err());
    }
}
