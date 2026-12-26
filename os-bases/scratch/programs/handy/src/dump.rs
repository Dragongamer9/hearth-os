//! `gcore -o FILE PID`: a program's memory as it is now, in a core file (FILE.PID), which gdb and other debuggers read. The program
//! goes on afterwards. The Task Manager's "Create dump file".

use crate::{names, option, read, Bad, R};
use std::io::{Read, Seek, SeekFrom, Write};

fn note(out: &mut Vec<u8>, kind: u32, d: &[u8]) {
    out.extend(5u32.to_le_bytes());
    out.extend((d.len() as u32).to_le_bytes());
    out.extend(kind.to_le_bytes());
    out.extend(b"CORE\0\0\0\0");
    out.extend(d);
    out.resize(out.len().next_multiple_of(4), 0);
}

/// A part of the program's memory: from, to, flags as ELF has them, and the file it came from.
#[derive(Debug, PartialEq)]
struct Part {
    from: u64,
    to: u64,
    flags: u32,
    offset: u64,
    file: String,
    whole: bool,
}

fn parts(maps: &str) -> Vec<Part> {
    maps.lines().filter_map(|l| {
        let mut f = l.splitn(6, ' ');
        let (range, perm, offset, _dev, _inode, name) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?, f.next().unwrap_or("").trim());
        let (a, b) = range.split_once('-')?;
        let x = |s: &str| u64::from_str_radix(s, 16).ok();
        let flag = |c: char, n: u32| if perm.contains(c) { n } else { 0 };
        // What can be read; not the kernel's own pages, and a device's memory isn't the program's.
        let readable = perm.starts_with('r') && name != "[vvar]" && name != "[vsyscall]" && name != "[vvar_vclock]" && !(name.starts_with("/dev/") && !name.starts_with("/dev/shm/"));
        Some(Part { from: x(a)?, to: x(b)?, flags: flag('r', 4) | flag('w', 2) | flag('x', 1), offset: x(offset)?, file: if name.starts_with('/') { name.into() } else { String::new() }, whole: readable })
    }).filter(|p: &Part| p.to > p.from).collect()
}

struct Held(Vec<i32>);
impl Drop for Held {
    fn drop(&mut self) {
        for t in &self.0 {
            unsafe { libc::ptrace(libc::PTRACE_DETACH, *t, 0usize, 0usize) };
        }
    }
}

/// Holds every thread still. New ones may start meanwhile: looked at again until there are none.
fn hold(pid: i32) -> Result<Held, String> {
    let mut held = Held(Vec::new());
    loop {
        let more: Vec<i32> = names(format!("/proc/{pid}/task")).iter().filter_map(|n| n.parse().ok()).filter(|t| !held.0.contains(t)).collect();
        if more.is_empty() {
            return if held.0.is_empty() { Err("there's no such program any more".into()) } else { Ok(held) };
        }
        for t in more {
            unsafe {
                if libc::ptrace(libc::PTRACE_SEIZE, t, 0usize, 0usize) < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.raw_os_error() == Some(libc::ESRCH) {
                        continue; // it ended just now
                    }
                    return Err(format!("{pid} can't be looked into: {e}"));
                }
                libc::ptrace(libc::PTRACE_INTERRUPT, t, 0usize, 0usize);
                let mut s = 0;
                libc::waitpid(t, &mut s, libc::__WALL);
                if libc::WIFSTOPPED(s) {
                    held.0.push(t);
                }
            }
        }
    }
}

fn registers(t: i32, kind: i32, size: usize) -> Vec<u8> {
    let mut b = vec![0u8; size];
    let mut v = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: size };
    if unsafe { libc::ptrace(libc::PTRACE_GETREGSET, t, kind as usize, &mut v) } < 0 {
        return vec![0; size];
    }
    b
}

pub fn write(pid: i32, to: &str) -> Result<u64, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let e = |e: std::io::Error| e.to_string();
    // Its memory first, while it may be opened; then everything while it's held.
    let mut mem = std::fs::File::open(format!("/proc/{pid}/mem")).map_err(|e| format!("{pid} can't be looked into: {e}"))?;
    let held = hold(pid)?;
    let all = parts(&std::fs::read_to_string(format!("/proc/{pid}/maps")).map_err(e)?);
    let stat = read(format!("/proc/{pid}/stat"));
    let after: Vec<&str> = stat.rsplit_once(')').map(|(_, r)| r.split_whitespace().collect()).unwrap_or_default();
    let n = |i: usize| after.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let mut notes = Vec::new();
    // Who it is (prpsinfo): 136 bytes.
    let mut p = vec![0u8; 136];
    for (at, v) in [(24, pid), (28, n(1)), (32, n(2)), (36, n(3))] {
        p[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    let name = read(format!("/proc/{pid}/comm"));
    p[40..40 + name.len().min(15)].copy_from_slice(&name.as_bytes()[..name.len().min(15)]);
    let line: Vec<u8> = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default().into_iter().map(|b| if b == 0 { b' ' } else { b }).take(79).collect();
    p[56..56 + line.len()].copy_from_slice(&line);
    note(&mut notes, 3, &p);
    // Each thread, the main one first: its registers (prstatus, 336 bytes: the general ones from 112), then the others.
    let mut threads = held.0.clone();
    threads.sort_by_key(|t| (*t != pid, *t));
    for t in threads {
        let mut s = vec![0u8; 336];
        s[32..36].copy_from_slice(&t.to_le_bytes());
        s[112..328].copy_from_slice(&registers(t, 1, 216));
        s[328] = 1;
        note(&mut notes, 1, &s);
        note(&mut notes, 2, &registers(t, 2, 512));
    }
    note(&mut notes, 6, &std::fs::read(format!("/proc/{pid}/auxv")).unwrap_or_default());
    // Which files are where (NT_FILE), so a debugger finds them.
    let files: Vec<&Part> = all.iter().filter(|p| !p.file.is_empty()).collect();
    let mut f = Vec::new();
    f.extend((files.len() as u64).to_le_bytes());
    f.extend(4096u64.to_le_bytes());
    files.iter().for_each(|p| [p.from, p.to, p.offset / 4096].iter().for_each(|v| f.extend(v.to_le_bytes())));
    files.iter().for_each(|p| {
        f.extend(p.file.as_bytes());
        f.push(0);
    });
    note(&mut notes, 0x4649_4c45, &f);

    let mut out = std::io::BufWriter::new(std::fs::File::options().write(true).create(true).truncate(true).mode(0o600).open(to).map_err(|x| format!("{to}: {x}"))?);
    let heads = 1 + all.len();
    if heads >= 0xFFFF {
        return Err("too many parts for a dump file".into());
    }
    let mut h = vec![0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    h.extend([4, 0, 62, 0, 1, 0, 0, 0]);
    h.extend([0u64.to_le_bytes(), 64u64.to_le_bytes(), 0u64.to_le_bytes()].concat());
    h.extend(0u32.to_le_bytes());
    [64u16, 56, heads as u16, 0, 0, 0].iter().for_each(|v| h.extend(v.to_le_bytes()));
    let head = |h: &mut Vec<u8>, kind: u32, flags: u32, at: u64, addr: u64, in_file: u64, size: u64, align: u64| {
        h.extend(kind.to_le_bytes());
        h.extend(flags.to_le_bytes());
        [at, addr, 0, in_file, size, align].iter().for_each(|v| h.extend(v.to_le_bytes()));
    };
    let first = (64 + heads * 56) as u64;
    head(&mut h, 4, 0, first, 0, notes.len() as u64, 0, 4);
    let mut at = (first + notes.len() as u64).next_multiple_of(4096);
    let start = at;
    for p in &all {
        let size = if p.whole { p.to - p.from } else { 0 };
        head(&mut h, 1, p.flags, at, p.from, size, p.to - p.from, 4096);
        at += size;
    }
    out.write_all(&h).map_err(e)?;
    out.write_all(&notes).map_err(e)?;
    out.write_all(&vec![0; (start - first - notes.len() as u64) as usize]).map_err(e)?;
    let mut b = vec![0u8; 1 << 20];
    for p in all.iter().filter(|p| p.whole) {
        let mut i = p.from;
        while i < p.to {
            let n = ((p.to - i) as usize).min(b.len());
            // What can't be read (a guard page, a file cut short) is zeroes, a page at a time.
            let whole = mem.seek(SeekFrom::Start(i)).and_then(|_| mem.read_exact(&mut b[..n]));
            if whole.is_err() {
                for (k, page) in b[..n].chunks_mut(4096).enumerate() {
                    if mem.seek(SeekFrom::Start(i + k as u64 * 4096)).and_then(|_| mem.read_exact(page)).is_err() {
                        page.fill(0);
                    }
                }
            }
            out.write_all(&b[..n]).map_err(|x| format!("{to}: {x}"))?;
            i += n as u64;
        }
    }
    out.flush().map_err(|x| format!("{to}: {x}"))?;
    Ok(at)
}

pub fn command(args: &[String]) -> R {
    let name = option(args, &["-o"]).unwrap_or("core".into());
    let pid = args.last().filter(|a| Some(a.as_str()) != Some(name.as_str())).and_then(|p| p.parse::<i32>().ok()).filter(|p| *p > 1).ok_or("gcore [-o FILE] PID")?;
    let to = format!("{name}.{pid}");
    match write(pid, &to) {
        Ok(n) => {
            println!("Saved corefile {to} ({} MB)", n >> 20);
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&to);
            Err(Bad(1, e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_programs_memory_and_it_goes_on() {
        // `cat` holds the words of its command line in its memory.
        let mut c = std::process::Command::new("cat").arg("-").arg("/nowhere/hearth-dump-mark").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let to = std::env::temp_dir().join(format!("hearth-dump-{}", std::process::id()));
        let to = to.to_string_lossy().to_string();
        let size = write(c.id() as i32, &to).unwrap();
        let b = std::fs::read(&to).unwrap();
        assert_eq!(b.len() as u64, size);
        assert_eq!((&b[..4], b[16], b[18]), (&b"\x7FELF"[..], 4, 62));
        assert!(b.windows(25).any(|w| w == b"/nowhere/hearth-dump-mark"));
        // A debugger reads it, where there is one: the program's place and its files.
        if let Ok(o) = std::process::Command::new("gdb").args(["-batch", "-ex", "info registers rip", "-ex", "info proc mappings", "/bin/cat", &to]).output() {
            let t = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
            assert!(t.contains("Core was generated by") && t.contains("hearth-dump-mark") && t.contains("libc.so"), "{t}");
        }
        std::fs::remove_file(&to).unwrap();
        // It still works.
        c.stdin.take().unwrap().write_all(b"still here\n").unwrap();
        let o = c.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "still here\n");
        assert!(write(999_999_9, "/tmp/x").is_err());
    }

    #[test]
    fn the_maps_are_read() {
        let p = parts("7f00-8000 r-xp 00001000 08:02 173521      /usr/lib/a b.so\n9000-a000 ---p 00000000 00:00 0 \nffff-1ffff r--p 00000000 00:00 0                  [vvar]\n");
        assert_eq!((p[0].file.as_str(), p[0].flags, p[0].offset, p[0].whole), ("/usr/lib/a b.so", 5, 4096, true));
        assert!(!p[1].whole && !p[2].whole);
    }
}
