//! Bounded, read-only Linux process resource observations.
//! Measurements are not limits or proof of workload containment.
use std::{
    fs::File,
    io::{self, Read},
};

const MAX_PROC_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessResources {
    pub user_cpu_ticks: u64,
    pub system_cpu_ticks: u64,
    pub resident_bytes: u64,
    pub threads: u64,
}

pub fn observe_self() -> io::Result<ProcessResources> {
    let stat = read_bounded("/proc/self/stat")?;
    let status = read_bounded("/proc/self/status")?;
    parse_resources(&stat, &status)
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid process resource evidence",
    )
}

fn read_bounded(path: &str) -> io::Result<String> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_PROC_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PROC_BYTES || !bytes.ends_with(b"\n") {
        return Err(invalid());
    }
    String::from_utf8(bytes).map_err(|_| invalid())
}

fn number(field: &str) -> io::Result<u64> {
    field.parse().map_err(|_| invalid())
}

fn unique_status<'a>(status: &'a str, key: &str) -> io::Result<&'a str> {
    let mut values = status.lines().filter_map(|line| line.strip_prefix(key));
    let value = values.next().ok_or_else(invalid)?;
    if values.next().is_some() {
        return Err(invalid());
    }
    Ok(value.trim())
}

fn parse_resources(stat: &str, status: &str) -> io::Result<ProcessResources> {
    // The command name may contain spaces and parentheses. The final closing
    // parenthesis precedes field 3 (state); utime/stime are fields 14/15.
    let (prefix, tail) = stat.rsplit_once(')').ok_or_else(invalid)?;
    let (_, command) = prefix.split_once('(').ok_or_else(invalid)?;
    if command.is_empty() || !tail.starts_with(' ') {
        return Err(invalid());
    }
    let mut fields = tail.split_whitespace();
    let user_cpu_ticks = number(fields.nth(11).ok_or_else(invalid)?)?;
    let system_cpu_ticks = number(fields.next().ok_or_else(invalid)?)?;

    let mut rss = unique_status(status, "VmRSS:")?.split_whitespace();
    let resident_kib = number(rss.next().ok_or_else(invalid)?)?;
    if rss.next() != Some("kB") || rss.next().is_some() {
        return Err(invalid());
    }
    let resident_bytes = resident_kib.checked_mul(1024).ok_or_else(invalid)?;
    let threads = number(unique_status(status, "Threads:")?)?;
    if threads == 0 {
        return Err(invalid());
    }
    Ok(ProcessResources {
        user_cpu_ticks,
        system_cpu_ticks,
        resident_bytes,
        threads,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT: &str = "1 (name with ) parentheses) S 0 0 0 0 0 0 0 0 0 0 12 34 0\n";

    #[test]
    fn parses_cpu_and_memory_observations() {
        let sample = parse_resources(STAT, "VmRSS:\t42 kB\nThreads:\t3\n").unwrap();
        assert_eq!(sample.user_cpu_ticks, 12);
        assert_eq!(sample.system_cpu_ticks, 34);
        assert_eq!(sample.resident_bytes, 42 * 1024);
        assert_eq!(sample.threads, 3);
    }

    #[test]
    fn rejects_incomplete_duplicate_and_overflowing_evidence() {
        for status in [
            "VmRSS: 1 kB\n",
            "VmRSS: 1 kB\nThreads: 0\n",
            "VmRSS: 1 MB\nThreads: 1\n",
            "VmRSS: 1 kB\nVmRSS: 2 kB\nThreads: 1\n",
            "VmRSS: 18446744073709551615 kB\nThreads: 1\n",
        ] {
            assert!(parse_resources(STAT, status).is_err());
        }
        assert!(parse_resources("1 (short) S", "VmRSS: 1 kB\nThreads: 1\n").is_err());
    }

    #[test]
    fn observes_current_test_process_without_mutation() {
        let resources = observe_self().unwrap();
        assert!(resources.threads > 0);
    }
}
