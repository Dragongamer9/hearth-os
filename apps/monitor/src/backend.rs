//! Linux resource sampling, exclusively on the worker thread. No process argv
//! or environment is read; measurements come from procfs and sysfs counters.
use std::{collections::HashMap, fs, io, os::unix::fs::MetadataExt, path::Path, time::Instant};

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub started: u64,
    pub name: String,
    pub user: String,
    pub state: char,
    pub cpu: f32,
    pub memory: u64,
    pub disk: Option<f64>,
    pub protected: bool,
}
#[derive(Clone, Default)]
pub struct Sample {
    pub processes: Vec<Process>,
    pub cpu: f32,
    pub cores: usize,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disk_read: f64,
    pub disk_write: f64,
    pub disk_busy: f32,
    pub network_rx: f64,
    pub network_tx: f64,
    pub network_name: String,
    pub uptime: f64,
    pub cpu_name: String,
}
#[derive(Clone)]
pub struct Service {
    pub name: String,
    pub state: String,
    pub description: String,
}
#[derive(Clone, Copy)]
struct Cpu {
    total: u64,
    idle: u64,
}
#[derive(Clone, Copy, Default)]
struct Previous {
    ticks: u64,
    io: Option<u64>,
}
#[derive(Clone, Copy, Default)]
struct Disk {
    read: u64,
    write: u64,
    busy: u64,
}
struct Stat {
    name: String,
    state: char,
    ticks: u64,
    started: u64,
    rss: u64,
}

fn stat(text: &str) -> Option<Stat> {
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    let fields: Vec<_> = text.get(close + 1..)?.split_whitespace().collect();
    Some(Stat {
        name: text.get(open + 1..close)?.into(),
        state: fields.first()?.chars().next()?,
        ticks: fields
            .get(11)?
            .parse::<u64>()
            .ok()?
            .saturating_add(fields.get(12)?.parse().ok()?),
        started: fields.get(19)?.parse().ok()?,
        rss: fields.get(21)?.parse::<i64>().ok()?.max(0) as u64,
    })
}
fn cpu(text: &str) -> Option<Cpu> {
    let values: Vec<u64> = text
        .lines()
        .find(|line| line.starts_with("cpu "))?
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    Some(Cpu {
        total: values.iter().sum(),
        idle: values.get(3)?.saturating_add(*values.get(4).unwrap_or(&0)),
    })
}
fn memory(text: &str) -> Option<(u64, u64)> {
    let values: HashMap<_, _> = text
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            Some((
                key,
                value
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()?
                    .saturating_mul(1024),
            ))
        })
        .collect();
    let total = *values.get("MemTotal")?;
    let available = values.get("MemAvailable").copied().unwrap_or_else(|| {
        ["MemFree", "Buffers", "Cached", "SReclaimable"]
            .iter()
            .map(|k| values.get(k).copied().unwrap_or(0))
            .sum::<u64>()
            .saturating_sub(values.get("Shmem").copied().unwrap_or(0))
    });
    Some((total.saturating_sub(available.min(total)), total))
}
fn rate(now: u64, before: u64, seconds: f64) -> f64 {
    now.saturating_sub(before) as f64 / seconds.max(0.001)
}
fn process_io(path: &Path) -> Option<u64> {
    let text = fs::read_to_string(path.join("io")).ok()?;
    let mut sum = 0;
    for key in ["read_bytes:", "write_bytes:"] {
        sum += text
            .lines()
            .find_map(|line| line.strip_prefix(key))?
            .trim()
            .parse::<u64>()
            .ok()?;
    }
    Some(sum)
}
fn disks() -> HashMap<String, Disk> {
    fs::read_to_string("/proc/diskstats")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let f: Vec<_> = line.split_whitespace().collect();
            let name = *f.get(2)?;
            if !Path::new("/sys/block").join(name).join("device").exists() {
                return None;
            }
            Some((
                name.to_owned(),
                Disk {
                    read: f.get(5)?.parse::<u64>().ok()?.saturating_mul(512),
                    write: f.get(9)?.parse::<u64>().ok()?.saturating_mul(512),
                    busy: f.get(12)?.parse().ok()?,
                },
            ))
        })
        .collect()
}
fn network() -> (String, u64, u64) {
    let route = fs::read_to_string("/proc/net/route")
        .unwrap_or_default()
        .lines()
        .skip(1)
        .find_map(|line| {
            let f: Vec<_> = line.split_whitespace().collect();
            (f.get(1) == Some(&"00000000")).then(|| f[0].to_owned())
        });
    let text = fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let interfaces: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let (name, counters) = line.split_once(':')?;
            let name = name.trim();
            if name == "lo" {
                return None;
            }
            let f: Vec<_> = counters.split_whitespace().collect();
            Some((
                name.to_owned(),
                f.first()?.parse::<u64>().ok()?,
                f.get(8)?.parse::<u64>().ok()?,
            ))
        })
        .collect();
    interfaces
        .iter()
        .find(|(name, _, _)| Some(name) == route.as_ref())
        .cloned()
        .or_else(|| interfaces.into_iter().max_by_key(|(_, rx, tx)| rx + tx))
        .unwrap_or_default()
}

pub struct Sampler {
    previous_cpu: Option<Cpu>,
    previous: HashMap<(u32, u64), Previous>,
    previous_disks: HashMap<String, Disk>,
    previous_network: (String, u64, u64),
    sampled: Instant,
    page: u64,
    users: HashMap<u32, String>,
    cpu_name: String,
}
impl Sampler {
    pub fn new() -> Self {
        // sysconf is local and does not spawn a subprocess per sample.
        let page = match unsafe { libc::sysconf(libc::_SC_PAGESIZE) } {
            n if n > 0 => n as u64,
            _ => 4096,
        };
        let users = fs::read_to_string("/etc/passwd")
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let f: Vec<_> = line.split(':').collect();
                Some((f.get(2)?.parse().ok()?, f.first()?.to_string()))
            })
            .collect();
        let cpu_name = fs::read_to_string("/proc/cpuinfo")
            .unwrap_or_default()
            .lines()
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                (key.trim() == "model name" || key.trim() == "Hardware")
                    .then(|| value.trim().into())
            })
            .unwrap_or_else(|| "Processor".into());
        Self {
            previous_cpu: None,
            previous: HashMap::new(),
            previous_disks: HashMap::new(),
            previous_network: Default::default(),
            sampled: Instant::now(),
            page,
            users,
            cpu_name,
        }
    }
    pub fn sample(&mut self) -> io::Result<Sample> {
        let now = Instant::now();
        let elapsed = now.duration_since(self.sampled).as_secs_f64();
        self.sampled = now;
        let text = fs::read_to_string("/proc/stat")?;
        let current = cpu(&text).ok_or_else(|| io::Error::other("CPU counters unavailable"))?;
        let delta = self
            .previous_cpu
            .map_or(0, |old| current.total.saturating_sub(old.total));
        let used = self.previous_cpu.map_or(0, |old| {
            delta.saturating_sub(current.idle.saturating_sub(old.idle))
        });
        let mut sample = Sample {
            cpu: if delta > 0 {
                used as f32 / delta as f32 * 100.0
            } else {
                0.0
            },
            cores: text
                .lines()
                .filter(|l| {
                    l.starts_with("cpu") && l.as_bytes().get(3).is_some_and(u8::is_ascii_digit)
                })
                .count(),
            cpu_name: self.cpu_name.clone(),
            ..Default::default()
        };
        let (used, total) = memory(&fs::read_to_string("/proc/meminfo")?)
            .ok_or_else(|| io::Error::other("Memory counters unavailable"))?;
        sample.memory_used = used;
        sample.memory_total = total;
        sample.uptime = fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| s.split_whitespace().next()?.parse().ok())
            .unwrap_or(0.0);
        let mut previous = HashMap::new();
        for entry in fs::read_dir("/proc")?.flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let path = entry.path();
            let Some(stat) = fs::read_to_string(path.join("stat"))
                .ok()
                .and_then(|s| stat(&s))
            else {
                continue;
            };
            let io = process_io(&path);
            let old = self.previous.get(&(pid, stat.started));
            let cpu = old.filter(|_| delta > 0).map_or(0.0, |old| {
                stat.ticks.saturating_sub(old.ticks) as f32 / delta as f32 * 100.0
            });
            let disk = old.and_then(|old| Some(rate(io?, old.io?, elapsed)));
            let uid = entry.metadata().map(|m| m.uid()).unwrap_or(u32::MAX);
            let user = self
                .users
                .get(&uid)
                .cloned()
                .unwrap_or_else(|| uid.to_string());
            let protected = pid <= 1 || pid == std::process::id() || stat.name == "lumen";
            previous.insert(
                (pid, stat.started),
                Previous {
                    ticks: stat.ticks,
                    io,
                },
            );
            sample.processes.push(Process {
                pid,
                started: stat.started,
                name: stat.name,
                user,
                state: stat.state,
                cpu: cpu.clamp(0.0, 100.0),
                memory: stat.rss.saturating_mul(self.page),
                disk,
                protected,
            });
        }
        let current_disks = disks();
        for (name, disk) in &current_disks {
            if let Some(old) = self.previous_disks.get(name) {
                sample.disk_read += rate(disk.read, old.read, elapsed);
                sample.disk_write += rate(disk.write, old.write, elapsed);
                sample.disk_busy = sample
                    .disk_busy
                    .max((rate(disk.busy, old.busy, elapsed) / 10.0).min(100.0) as f32);
            }
        }
        let current_network = network();
        sample.network_name = current_network.0.clone();
        if current_network.0 == self.previous_network.0 {
            sample.network_rx = rate(current_network.1, self.previous_network.1, elapsed);
            sample.network_tx = rate(current_network.2, self.previous_network.2, elapsed);
        }
        self.previous_cpu = Some(current);
        self.previous = previous;
        self.previous_disks = current_disks;
        self.previous_network = current_network;
        sample.processes.sort_by_key(|p| p.pid);
        Ok(sample)
    }
}

pub fn end_task(pid: u32, started: u64) -> io::Result<()> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let fd = unsafe { OwnedFd::from_raw_fd(raw as i32) };
    let text = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    let current = stat(&text).ok_or_else(|| io::Error::other("The process exited"))?;
    if current.started != started {
        return Err(io::Error::other(
            "The selected process has exited; its PID was reused",
        ));
    }
    if pid <= 1 || pid == std::process::id() || current.name == "lumen" {
        return Err(io::Error::other("This desktop process is protected"));
    }
    if unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            libc::SIGTERM,
            std::ptr::null::<libc::siginfo_t>(),
            0,
        )
    } == 0
    {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
pub fn services() -> io::Result<Vec<Service>> {
    let output = std::process::Command::new("systemctl")
        .args([
            "list-units",
            "--type=service",
            "--all",
            "--no-pager",
            "--no-legend",
            "--plain",
        ])
        .env("LC_ALL", "C")
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("System services unavailable"));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let f: Vec<_> = line.split_whitespace().collect();
            if f.len() < 4 {
                return None;
            }
            Some(Service {
                name: f[0].trim_end_matches(".service").into(),
                state: f[3].into(),
                description: f[4..].join(" "),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_process_names_with_spaces_and_parentheses_and_uses_start_time() {
        let fields = [
            "S", "1", "0", "0", "0", "0", "0", "0", "0", "0", "0", "42", "8", "0", "0", "0", "0",
            "0", "0", "12345", "2000", "25",
        ];
        let s = stat(&format!("123 (a (busy) app) {}", fields.join(" "))).unwrap();
        assert_eq!(s.name, "a (busy) app");
        assert_eq!(s.ticks, 50);
        assert_eq!(s.started, 12345);
        assert_eq!(s.rss, 25);
        assert!(stat("process vanished").is_none());
    }
    #[test]
    fn cpu_counters_do_not_count_guest_time_twice_and_memory_uses_available() {
        let s = cpu("cpu 10 2 3 20 5 1 1 0 8 2\n").unwrap();
        assert_eq!(s.total, 42);
        assert_eq!(s.idle, 25);
        assert_eq!(
            memory("MemTotal: 1000 kB\nMemAvailable: 400 kB\n"),
            Some((600 * 1024, 1000 * 1024))
        );
        assert_eq!(rate(3, 10, 1.0), 0.0);
    }
    #[test]
    fn end_task_terminates_only_the_child_selected_by_its_start_time() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let pid = child.id();
        let current = stat(&fs::read_to_string(format!("/proc/{pid}/stat")).unwrap()).unwrap();
        let result = end_task(pid, current.started);
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result.unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(2);
        while Instant::now() < deadline {
            if child.try_wait().unwrap().is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("owned child did not exit after End task");
    }

    #[test]
    #[ignore = "read-only sampling check on the running Linux host"]
    fn live_sampler_reads_real_processes_and_bounded_usage() {
        let mut sampler = Sampler::new();
        let first = sampler.sample().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let next = sampler.sample().unwrap();
        assert!(first.memory_total > 0 && first.memory_used <= first.memory_total);
        assert!(next.cores > 0 && (0.0..=100.0).contains(&next.cpu));
        assert!(next.processes.iter().any(|p| p.pid == std::process::id()));
        println!(
            "Sampled {} processes, {} CPUs, {:.1}% CPU, {} MiB memory",
            next.processes.len(),
            next.cores,
            next.cpu,
            next.memory_total / 1048576
        );
    }

    #[test]
    fn refuses_to_signal_critical_processes_and_stale_process_identity() {
        assert!(end_task(1, 0).is_err());
        let pid = std::process::id();
        let current = stat(&fs::read_to_string(format!("/proc/{pid}/stat")).unwrap()).unwrap();
        assert!(end_task(pid, current.started).is_err());
        assert!(end_task(pid, current.started.wrapping_add(1)).is_err());
    }
}
