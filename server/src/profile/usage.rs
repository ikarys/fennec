//! CPU, memory and GPU usage for Fennec and its descendants.
//! Linux only: reads /proc and, when present, nvidia-smi.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Clock ticks per second on Linux.
const TICKS_PER_SECOND: u64 = 100;
/// Bytes in one Linux page.
const PAGE_SIZE_BYTES: u64 = 4096;
/// Kilobytes in one megabyte.
const KB_PER_MB: u64 = 1024;
/// Bytes in one megabyte.
const BYTES_PER_MB: u64 = 1_048_576;

/// CPU and memory usage of a set of processes.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Load {
    /// CPU percent, 100 is one full core.
    pub cpu_percent: f64,
    /// Resident memory in megabytes.
    pub memory_mb: f64,
    /// Number of processes counted.
    pub processes: usize,
}

/// One GPU reading from nvidia-smi.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Gpu {
    /// GPU name as reported by nvidia-smi.
    pub name: String,
    /// GPU utilisation percent.
    pub percent: f64,
    /// Used GPU memory in megabytes.
    pub memory_mb: f64,
    /// Total GPU memory in megabytes.
    pub memory_total_mb: f64,
}

/// One usage sample for Fennec, its descendants and the machine.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Sample {
    /// Unix timestamp in seconds.
    pub at: f64,
    /// Usage of the Fennec process itself.
    pub fennec: Load,
    /// Usage of every descendant process together.
    pub engine: Load,
    /// Used memory of the whole machine in megabytes.
    pub memory_used_mb: f64,
    /// Total memory of the whole machine in megabytes.
    pub memory_total_mb: f64,
    /// GPU readings supplied to this reading.
    pub gpus: Vec<Gpu>,
}

/// Parsed /proc/<pid>/stat entry.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProcStat {
    /// Process id.
    pub pid: u32,
    /// Parent process id.
    pub ppid: u32,
    /// Total CPU ticks (utime + stime).
    pub ticks: u64,
    /// Resident set size in pages.
    pub rss_pages: i64,
}

/// Whole-machine memory from /proc/meminfo.
#[derive(Debug, Clone, Default, PartialEq)]
struct MemInfo {
    /// Used memory in megabytes.
    pub used_mb: f64,
    /// Total memory in megabytes.
    pub total_mb: f64,
}

/// Keeps previous CPU ticks per pid to compute percentages.
#[derive(Debug, Default)]
pub struct Meter {
    /// CPU ticks from the previous reading, by pid.
    prev_ticks: HashMap<u32, u64>,
    /// Timestamp of the previous reading, if any.
    prev_at: Option<f64>,
}

impl Meter {
    /// Creates a meter with no previous reading.
    pub fn new() -> Meter {
        Self::default()
    }

    /// Takes a sample, using previous ticks for CPU percentages.
    pub fn read(&mut self, gpus: Vec<Gpu>) -> Sample {
        let at = unix_seconds();
        let procs = read_all_processes();
        let self_pid = std::process::id();
        let descendant_ids = descendants(self_pid, &procs);
        let elapsed = self.prev_at.map_or(0.0, |prev| at - prev);
        let fennec = if procs.contains_key(&self_pid) {
            load_for(&[self_pid], &procs, &self.prev_ticks, elapsed)
        } else {
            Load::default()
        };
        let engine = load_for(&descendant_ids, &procs, &self.prev_ticks, elapsed);
        let mut next_ticks = HashMap::new();
        for pid in std::iter::once(self_pid).chain(descendant_ids.iter().copied()) {
            if let Some(stat) = procs.get(&pid) {
                next_ticks.insert(pid, stat.ticks);
            }
        }
        self.prev_ticks = next_ticks;
        self.prev_at = Some(at);
        let mem = read_meminfo();
        Sample {
            at,
            fennec,
            engine,
            memory_used_mb: mem.used_mb,
            memory_total_mb: mem.total_mb,
            gpus,
        }
    }
}

/// Runs nvidia-smi under a timeout, empty when it fails.
pub fn gpus() -> Vec<Gpu> {
    let output = Command::new("timeout")
        .args([
            "-s",
            "KILL",
            "6",
            "nvidia-smi",
            "--query-gpu=name,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output();
    match output {
        Ok(out) if out.status.success() => parse_gpus_csv(&String::from_utf8_lossy(&out.stdout)),
        _ => Vec::new(),
    }
}

/// Parses one /proc/<pid>/stat line, using the last ')' as the end of the name.
fn parse_stat(line: &str) -> Option<ProcStat> {
    let close = line.rfind(')')?;
    let (head, rest) = line.split_at(close + 1);
    let open = head.find('(')?;
    let pid: u32 = head[..open].trim().parse().ok()?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if fields.len() < 22 {
        return None;
    }
    let ppid: u32 = fields[1].parse().ok()?;
    let utime: u64 = fields[11].parse().ok()?;
    let stime: u64 = fields[12].parse().ok()?;
    let rss_pages: i64 = fields[21].parse().ok()?;
    Some(ProcStat {
        pid,
        ppid,
        ticks: utime.saturating_add(stime),
        rss_pages,
    })
}

/// Parses /proc/meminfo text into used and total memory.
fn parse_meminfo(text: &str) -> MemInfo {
    let mut total_kb: u64 = 0;
    let mut available_kb: Option<u64> = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(value) = parts.next() else {
            continue;
        };
        let Ok(kb) = value.parse::<u64>() else {
            continue;
        };
        match key.strip_suffix(':') {
            Some("MemTotal") => total_kb = kb,
            Some("MemAvailable") => available_kb = Some(kb),
            _ => {}
        }
    }
    let total_mb = total_kb as f64 / KB_PER_MB as f64;
    let used_mb = total_kb.saturating_sub(available_kb.unwrap_or(0)) as f64 / KB_PER_MB as f64;
    MemInfo { used_mb, total_mb }
}

/// Parses nvidia-smi csv output into GPU readings.
fn parse_gpus_csv(text: &str) -> Vec<Gpu> {
    let mut gpus = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 4 {
            continue;
        }
        let name = parts[0].trim();
        if name.is_empty() {
            continue;
        }
        gpus.push(Gpu {
            name: name.to_owned(),
            percent: parse_number(parts[1].trim()),
            memory_mb: parse_number(parts[2].trim()),
            memory_total_mb: parse_number(parts[3].trim()),
        });
    }
    gpus
}

/// Parses a csv number, treating `[N/A]` and junk as zero.
fn parse_number(value: &str) -> f64 {
    match value {
        "[N/A]" => 0.0,
        _ => value.parse::<f64>().unwrap_or(0.0),
    }
}

/// Finds every descendant of `root` by walking ppid links.
fn descendants(root: u32, procs: &HashMap<u32, ProcStat>) -> Vec<u32> {
    if !procs.contains_key(&root) {
        return Vec::new();
    }
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for stat in procs.values() {
        if stat.pid != stat.ppid {
            children.entry(stat.ppid).or_default().push(stat.pid);
        }
    }
    let mut visited: HashSet<u32> = HashSet::new();
    visited.insert(root);
    let mut stack: Vec<u32> = vec![root];
    let mut result = Vec::new();
    while let Some(pid) = stack.pop() {
        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                if visited.insert(kid) {
                    result.push(kid);
                    stack.push(kid);
                }
            }
        }
    }
    result.sort_unstable();
    result
}

/// Computes usage for `pids` from current stats and previous ticks.
fn load_for(
    pids: &[u32],
    procs: &HashMap<u32, ProcStat>,
    prev_ticks: &HashMap<u32, u64>,
    elapsed: f64,
) -> Load {
    let mut delta_ticks: u64 = 0;
    let mut memory_mb = 0.0;
    let mut processes = 0usize;
    for &pid in pids {
        if let Some(stat) = procs.get(&pid) {
            processes += 1;
            delta_ticks =
                delta_ticks.saturating_add(ticks_delta(prev_ticks.get(&pid).copied(), stat.ticks));
            memory_mb += memory_mb_from_rss(stat.rss_pages);
        }
    }
    Load {
        cpu_percent: cpu_percent(delta_ticks, elapsed),
        memory_mb,
        processes,
    }
}

/// Ticks used since the previous reading; new pids count from zero, drops count as zero.
fn ticks_delta(previous: Option<u64>, current: u64) -> u64 {
    match previous {
        Some(prev) if current >= prev => current - prev,
        Some(_) => 0,
        None => current,
    }
}

/// Converts tick delta and elapsed seconds into a percent, 100 is one core.
fn cpu_percent(delta_ticks: u64, elapsed: f64) -> f64 {
    if elapsed <= 0.0 {
        0.0
    } else {
        delta_ticks as f64 / TICKS_PER_SECOND as f64 / elapsed * 100.0
    }
}

/// Converts resident pages into megabytes, clamping negatives to zero.
fn memory_mb_from_rss(rss_pages: i64) -> f64 {
    if rss_pages <= 0 {
        0.0
    } else {
        rss_pages as f64 * PAGE_SIZE_BYTES as f64 / BYTES_PER_MB as f64
    }
}

/// Reads a text file, propagating I/O errors.
fn read_file(path: &str) -> io::Result<String> {
    fs::read_to_string(path)
}

/// Reads and parses one /proc/<pid>/stat file.
fn read_stat(pid: u32) -> Option<ProcStat> {
    read_file(&format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|text| parse_stat(&text))
}

/// Reads every /proc/<pid>/stat entry, skipping unreadable ones.
fn read_all_processes() -> HashMap<u32, ProcStat> {
    let mut procs = HashMap::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return procs;
    };
    for entry in entries.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if let Some(stat) = read_stat(pid) {
            procs.insert(stat.pid, stat);
        }
    }
    procs
}

/// Reads and parses /proc/meminfo, defaulting when unavailable.
fn read_meminfo() -> MemInfo {
    read_file("/proc/meminfo").map_or(MemInfo::default(), |text| parse_meminfo(&text))
}

/// Current unix time in seconds, zero before the epoch.
fn unix_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Behaviour tests for parsing, descendants and Meter.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Builds a minimal stat line with the given fields.
    fn stat_line(pid: u32, ppid: u32, utime: u64, stime: u64, rss: i64) -> String {
        format!("{pid} (test) S {ppid} 0 0 0 0 0 0 0 0 0 {utime} {stime} 0 0 0 0 0 0 0 0 {rss} 0")
    }

    /// Builds a process entry for descendant and load tests.
    fn make_stat(pid: u32, ppid: u32, ticks: u64, rss_pages: i64) -> ProcStat {
        ProcStat {
            pid,
            ppid,
            ticks,
            rss_pages,
        }
    }

    /// Parses a plain stat line.
    #[test]
    fn parse_stat_plain() {
        let stat = parse_stat(&stat_line(42, 1, 10, 20, 512)).unwrap();
        assert_eq!(stat.pid, 42);
        assert_eq!(stat.ppid, 1);
        assert_eq!(stat.ticks, 30);
        assert_eq!(stat.rss_pages, 512);
    }

    /// Parses a stat line whose name holds spaces and parentheses.
    #[test]
    fn parse_stat_weird_comm() {
        let line = "42 (my (weird) proc) S 1 0 0 0 0 0 0 0 0 0 10 20 0 0 0 0 0 0 0 0 512 0";
        let stat = parse_stat(line).unwrap();
        assert_eq!(stat.pid, 42);
        assert_eq!(stat.ppid, 1);
        assert_eq!(stat.ticks, 30);
        assert_eq!(stat.rss_pages, 512);
    }

    /// Rejects a stat line without a closing parenthesis.
    #[test]
    fn parse_stat_no_close_paren() {
        assert_eq!(parse_stat("1 (test S 0 0 0"), None);
    }

    /// Rejects a stat line that is too short.
    #[test]
    fn parse_stat_too_short() {
        assert_eq!(parse_stat("1 (test) S 0"), None);
    }

    /// Rejects a stat line with a bad ppid.
    #[test]
    fn parse_stat_bad_ppid() {
        let line = "1 (test) S x 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0";
        assert_eq!(parse_stat(line), None);
    }

    /// Rejects a stat line with a bad rss value.
    #[test]
    fn parse_stat_bad_rss() {
        let line = stat_line(1, 0, 10, 20, 100).replace(" 100 0", " x 0");
        assert_eq!(parse_stat(&line), None);
    }

    /// Parses meminfo with both totals.
    #[test]
    fn parse_meminfo_normal() {
        let text = "MemTotal:       16384000 kB\nMemFree:         1000000 kB\nMemAvailable:    8192000 kB\n";
        let mem = parse_meminfo(text);
        assert_eq!(mem.total_mb, 16000.0);
        assert_eq!(mem.used_mb, 8000.0);
    }

    /// Treats missing MemAvailable as fully used.
    #[test]
    fn parse_meminfo_missing_available() {
        let mem = parse_meminfo("MemTotal: 1024 kB\n");
        assert_eq!(mem.total_mb, 1.0);
        assert_eq!(mem.used_mb, 1.0);
    }

    /// Parses empty meminfo as zero.
    #[test]
    fn parse_meminfo_empty() {
        assert_eq!(parse_meminfo(""), MemInfo::default());
    }

    /// Ignores meminfo lines with a bad value.
    #[test]
    fn parse_meminfo_bad_value() {
        let mem = parse_meminfo("MemTotal: not-a-number kB\nMemAvailable: 512 kB\n");
        assert_eq!(mem.total_mb, 0.0);
        assert_eq!(mem.used_mb, 0.0);
    }

    /// Parses one nvidia-smi csv row.
    #[test]
    fn parse_gpus_csv_normal() {
        let gpus = parse_gpus_csv("NVIDIA GeForce RTX 4090, 42, 1024, 24576\n");
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 4090");
        assert_eq!(gpus[0].percent, 42.0);
        assert_eq!(gpus[0].memory_mb, 1024.0);
        assert_eq!(gpus[0].memory_total_mb, 24576.0);
    }

    /// Treats `[N/A]` csv values as zero.
    #[test]
    fn parse_gpus_csv_na() {
        let gpus = parse_gpus_csv("GPU, [N/A], [N/A], [N/A]\n");
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].percent, 0.0);
        assert_eq!(gpus[0].memory_mb, 0.0);
        assert_eq!(gpus[0].memory_total_mb, 0.0);
    }

    /// Skips blank and short csv lines.
    #[test]
    fn parse_gpus_csv_skips_short_and_blank() {
        let gpus = parse_gpus_csv("\nshort, 1\n\nGood, 10, 20, 30\n");
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].name, "Good");
    }

    /// Treats bad csv numbers as zero.
    #[test]
    fn parse_gpus_csv_bad_numbers() {
        let gpus = parse_gpus_csv("GPU, junk, , 30\n");
        assert_eq!(gpus[0].percent, 0.0);
        assert_eq!(gpus[0].memory_mb, 0.0);
        assert_eq!(gpus[0].memory_total_mb, 30.0);
    }

    /// Parses csv read back from a temp file.
    #[test]
    fn parse_gpus_csv_from_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gpus.csv");
        std::fs::write(&path, "GPU, 5, 6, 7\n").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let gpus = parse_gpus_csv(&text);
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].percent, 5.0);
    }

    /// Computes tick deltas for new, existing and dropped counters.
    #[test]
    fn ticks_delta_cases() {
        assert_eq!(ticks_delta(Some(50), 100), 50);
        assert_eq!(ticks_delta(None, 100), 100);
        assert_eq!(ticks_delta(Some(200), 100), 0);
        assert_eq!(ticks_delta(Some(100), 100), 0);
    }

    /// Converts tick deltas into percents.
    #[test]
    fn cpu_percent_cases() {
        assert_eq!(cpu_percent(100, 1.0), 100.0);
        assert_eq!(cpu_percent(50, 1.0), 50.0);
        assert_eq!(cpu_percent(100, 0.0), 0.0);
        assert_eq!(cpu_percent(100, -1.0), 0.0);
    }

    /// Converts resident pages into megabytes.
    #[test]
    fn memory_mb_from_rss_cases() {
        assert_eq!(memory_mb_from_rss(256), 1.0);
        assert_eq!(memory_mb_from_rss(1024), 4.0);
        assert_eq!(memory_mb_from_rss(0), 0.0);
        assert_eq!(memory_mb_from_rss(-10), 0.0);
    }

    /// Finds recursive descendants and ignores unrelated processes.
    #[test]
    fn descendants_recursive() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 0, 0, 0));
        procs.insert(2, make_stat(2, 1, 0, 0));
        procs.insert(3, make_stat(3, 2, 0, 0));
        procs.insert(4, make_stat(4, 1, 0, 0));
        procs.insert(5, make_stat(5, 999, 0, 0));
        assert_eq!(descendants(1, &procs), vec![2, 3, 4]);
    }

    /// Handles ppid cycles without looping forever.
    #[test]
    fn descendants_cycle() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 2, 0, 0));
        procs.insert(2, make_stat(2, 1, 0, 0));
        procs.insert(3, make_stat(3, 2, 0, 0));
        assert_eq!(descendants(1, &procs), vec![2, 3]);
    }

    /// Returns no descendants for a missing root.
    #[test]
    fn descendants_missing_root() {
        let procs = HashMap::new();
        assert_eq!(descendants(1, &procs), Vec::<u32>::new());
    }

    /// Uses previous ticks for an existing pid.
    #[test]
    fn load_for_uses_previous_ticks() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 0, 150, 256));
        let mut prev = HashMap::new();
        prev.insert(1, 50);
        let load = load_for(&[1], &procs, &prev, 2.0);
        assert_eq!(load.cpu_percent, 50.0);
        assert_eq!(load.memory_mb, 1.0);
        assert_eq!(load.processes, 1);
    }

    /// Counts a new pid from zero ticks.
    #[test]
    fn load_for_new_pid() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 0, 100, 0));
        let load = load_for(&[1], &procs, &HashMap::new(), 1.0);
        assert_eq!(load.cpu_percent, 100.0);
    }

    /// Counts a dropped tick counter as zero.
    #[test]
    fn load_for_ticks_went_down() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 0, 100, 0));
        let mut prev = HashMap::new();
        prev.insert(1, 200);
        let load = load_for(&[1], &procs, &prev, 1.0);
        assert_eq!(load.cpu_percent, 0.0);
    }

    /// Sums several processes together.
    #[test]
    fn load_for_sums() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 0, 50, 256));
        procs.insert(2, make_stat(2, 0, 50, 256));
        let load = load_for(&[1, 2], &procs, &HashMap::new(), 1.0);
        assert_eq!(load.cpu_percent, 100.0);
        assert_eq!(load.memory_mb, 2.0);
        assert_eq!(load.processes, 2);
    }

    /// Gives zero percent when elapsed time is zero.
    #[test]
    fn load_for_zero_elapsed() {
        let mut procs = HashMap::new();
        procs.insert(1, make_stat(1, 0, 100, 0));
        let load = load_for(&[1], &procs, &HashMap::new(), 0.0);
        assert_eq!(load.cpu_percent, 0.0);
    }

    /// Gives a default load for missing pids.
    #[test]
    fn load_for_missing_pid() {
        let load = load_for(&[99], &HashMap::new(), &HashMap::new(), 1.0);
        assert_eq!(load, Load::default());
    }

    /// First Meter reading has zero CPU percent and counts itself.
    #[test]
    fn meter_first_reading() {
        let sample = Meter::new().read(vec![]);
        assert!(sample.at > 0.0);
        assert_eq!(sample.fennec.cpu_percent, 0.0);
        assert_eq!(sample.engine.cpu_percent, 0.0);
        assert_eq!(sample.fennec.processes, 1);
        assert!(sample.memory_total_mb > 0.0);
        assert!(sample.memory_used_mb <= sample.memory_total_mb);
    }

    /// Second Meter reading has finite, non-negative CPU percent.
    #[test]
    fn meter_second_reading() {
        let mut meter = Meter::new();
        let _ = meter.read(vec![]);
        let sample = meter.read(vec![]);
        assert!(sample.fennec.cpu_percent >= 0.0);
        assert!(sample.fennec.cpu_percent.is_finite());
        assert!(sample.engine.cpu_percent >= 0.0);
    }

    /// Meter passes supplied GPUs through unchanged.
    #[test]
    fn meter_passes_gpus_through() {
        let gpu = Gpu {
            name: "Test".to_owned(),
            percent: 42.0,
            memory_mb: 1.0,
            memory_total_mb: 2.0,
        };
        let sample = Meter::new().read(vec![gpu.clone()]);
        assert_eq!(sample.gpus, vec![gpu]);
    }

    /// `gpus()` does not panic and returns finite percents.
    #[test]
    fn gpus_does_not_panic() {
        let result = gpus();
        assert!(result.iter().all(|g| g.percent.is_finite()));
    }

    /// Defaults are zeroed.
    #[test]
    fn defaults_are_zeroed() {
        assert_eq!(
            Load::default(),
            Load {
                cpu_percent: 0.0,
                memory_mb: 0.0,
                processes: 0
            }
        );
        assert_eq!(Gpu::default().name, "");
        assert_eq!(Sample::default().gpus, Vec::<Gpu>::new());
    }

    /// Reading /proc finds the current process.
    #[test]
    fn read_all_processes_contains_self() {
        let procs = read_all_processes();
        assert!(procs.contains_key(&std::process::id()));
    }

    /// Reading meminfo gives a positive total.
    #[test]
    fn read_meminfo_total_positive() {
        let mem = read_meminfo();
        assert!(mem.total_mb > 0.0);
        assert!(mem.used_mb <= mem.total_mb);
    }
}
