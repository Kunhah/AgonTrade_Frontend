//! Tokio runtime sized from this container's CPU quota, not the host's cores.
//!
//! `#[tokio::main]` sizes its worker pool with `available_parallelism()`, which
//! on Linux reports the process's CPU *affinity mask*. A Docker `cpus:` limit is
//! a CFS bandwidth quota (`cpu.max`), not an affinity mask, and it leaves that
//! mask alone. This service runs under a 0.30-CPU cap, so on an eight-core host
//! it was starting eight worker threads to share less than a third of one core.
//! The kernel gives the cgroup its slice and then throttles; with eight runnable
//! workers the process spends a meaningful part of that slice migrating between
//! cores and waking workers that park again immediately.
//!
//! `TOKIO_WORKER_THREADS` and `TOKIO_MAX_BLOCKING_THREADS` still win when set.

use std::fs;
use std::time::Duration;

/// Idle blocking threads are kept this long before Tokio retires them. The
/// 10 s default is shorter than the gap between this server's periodic tasks,
/// so the same threads were created and destroyed on every cycle.
const BLOCKING_THREAD_KEEP_ALIVE: Duration = Duration::from_secs(60);

/// Worker-thread count: the CPU quota rounded up, never more than the host has.
pub fn worker_threads() -> usize {
    if let Some(explicit) = env_usize("TOKIO_WORKER_THREADS") {
        return explicit.max(1);
    }
    let host = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    match cgroup_cpu_quota() {
        Some(quota) => (quota.ceil() as usize).clamp(1, host),
        None => host,
    }
}

/// Blocking-pool ceiling. Tokio's 512 default is sized for a whole machine.
pub fn max_blocking_threads() -> usize {
    if let Some(explicit) = env_usize("TOKIO_MAX_BLOCKING_THREADS") {
        return explicit.max(1);
    }
    (worker_threads() * 8).clamp(16, 128)
}

/// Build the process runtime. Use this instead of `#[tokio::main]`.
pub fn build() -> std::io::Result<tokio::runtime::Runtime> {
    let workers = worker_threads();
    let blocking = max_blocking_threads();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .max_blocking_threads(blocking)
        .thread_keep_alive(BLOCKING_THREAD_KEEP_ALIVE)
        .thread_name("agon-web")
        .enable_all()
        .build()?;
    tracing::info!(
        worker_threads = workers,
        max_blocking_threads = blocking,
        cpu_quota = ?cgroup_cpu_quota(),
        host_parallelism = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
        "tokio runtime sized from CPU quota"
    );
    Ok(runtime)
}

fn env_usize(key: &str) -> Option<usize> {
    std::env::var(key).ok()?.trim().parse::<usize>().ok()
}

/// The cgroup CPU quota in whole CPUs, or `None` when unlimited or unreadable.
fn cgroup_cpu_quota() -> Option<f64> {
    cgroup_v2_quota().or_else(cgroup_v1_quota)
}

/// cgroup v2: `cpu.max` holds "<quota> <period>" in microseconds, with the
/// literal `max` standing for unlimited.
fn cgroup_v2_quota() -> Option<f64> {
    let raw = fs::read_to_string("/sys/fs/cgroup/cpu.max").ok()?;
    let mut parts = raw.split_whitespace();
    let quota = parts.next()?;
    if quota == "max" {
        return None;
    }
    let quota: f64 = quota.parse().ok()?;
    let period: f64 = parts.next()?.parse().ok()?;
    if quota > 0.0 && period > 0.0 {
        Some(quota / period)
    } else {
        None
    }
}

/// cgroup v1: two files, and a quota of -1 means unlimited.
fn cgroup_v1_quota() -> Option<f64> {
    let quota: f64 = fs::read_to_string("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if quota <= 0.0 {
        return None;
    }
    let period: f64 = fs::read_to_string("/sys/fs/cgroup/cpu/cpu.cfs_period_us")
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if period > 0.0 {
        Some(quota / period)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_at_least_one_worker() {
        assert!(worker_threads() >= 1);
    }

    #[test]
    fn the_blocking_pool_stays_within_its_bounds() {
        let n = max_blocking_threads();
        assert!((16..=128).contains(&n), "unexpected blocking pool size: {n}");
    }
}
