//! What an app of Hearth's tells the one log of Hearth from scratch (os-bases/scratch/LOGS.md): that it started, ended or broke and why, what
//! was pressed in it, whether that worked, and the errors it showed. One file for both families of apps (no crate, so no Cargo.lock changes):
//! hearth-ui's (`hearth_ui::onelog`) and the web ones (apptheme.rs).
//!
//! Only Hearth's own words are ever written: a text is kept as far as it stands in the app itself (its program, its pages, the helper it asked)
//! or is one of the system's error words; all else, which can be a name, a file or something typed, becomes "[…]". The keeper cleans it once
//! more. Where nobody keeps that log (Hearth for Debian, Windows) nothing here does anything, and nowhere does an app wait for it.
#![allow(dead_code)]

#[cfg(target_os = "linux")]
pub use on::*;
#[cfg(not(target_os = "linux"))]
pub use off::*;

#[cfg(not(target_os = "linux"))]
mod off {
    pub fn begin(_: &str) {}
    pub fn end(_: &str) {}
    pub fn on() -> bool { false }
    pub fn pages(_: impl FnOnce() -> Vec<Vec<u8>> + Send + 'static) {}
    pub fn pressed(_: Vec<String>, _: &str) {}
    pub fn changed(_: String, _: String) {}
    pub fn shown(_: &str, _: bool) {}
    pub fn asked(_: String, _: Option<String>, _: String, _: u64) {}
    pub fn noted(_: String) {}
}

#[cfg(target_os = "linux")]
mod on {
    use std::collections::HashMap;
    use std::io::Write;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::os::unix::net::UnixDatagram;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{sync_channel, SyncSender};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant, SystemTime};

    fn run() -> PathBuf {
        std::env::var_os("HEARTH_LOG_RUN").map(PathBuf::from).unwrap_or_else(|| "/run/hearth/log".into())
    }

    /// Whether anybody keeps the log here.
    pub fn on() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| run().is_dir())
    }

    static PART: OnceLock<String> = OnceLock::new();
    static SINCE: OnceLock<Instant> = OnceLock::new();
    static ENDED: AtomicBool = AtomicBool::new(false);

    fn js(s: &str) -> String {
        let mut o = String::with_capacity(s.len() + 2);
        o.push('"');
        for c in s.chars().take(1500) {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                c if (c as u32) < 32 => o.push(' '),
                c => o.push(c),
            }
        }
        o.push('"');
        o
    }

    /// A line, handed in now (send.rs of the log says how; the file is where lines wait while nobody takes them).
    fn send(level: &str, what: &str, ended: &str, ms: Option<u64>) {
        if !on() {
            return;
        }
        let at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let up = std::fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split(' ').next()?.parse::<f64>().ok()).unwrap_or(0.0);
        let uid = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
        let line = format!(
            "{{\"t\":{at},\"b\":{},\"l\":\"{level}\",\"p\":{},\"n\":{},\"u\":{uid},\"w\":{},\"e\":{},\"d\":{}}}",
            (up * 1000.0) as u64,
            js(PART.get().map_or("an app", |p| p)),
            std::process::id(),
            js(what),
            js(ended),
            ms.map_or("null".into(), |m| m.to_string())
        );
        let gone = UnixDatagram::unbound().and_then(|s| {
            s.set_nonblocking(true)?;
            s.send_to(line.as_bytes(), run().join("in"))
        });
        if gone.is_err() {
            let f = run().join("waiting").join(format!("{uid}.jsonl"));
            if std::fs::metadata(&f).is_ok_and(|m| m.len() > 512 << 10) {
                return;
            }
            // (O_NOFOLLOW)
            if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(0o400000).open(&f) {
                let _ = o.write_all((line + "\n").as_bytes());
            }
        }
    }

    /// The first thing an app does (again: nothing). What breaks it is written down too.
    pub fn begin(app: &str) {
        if !on() || PART.set(app.trim_start_matches("hearth-").to_string()).is_err() {
            return;
        }
        let _ = SINCE.set(Instant::now());
        send("info", "starts", "", None);
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            let why = p.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            let at = p.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
            // (a thread that breaks isn't always the end of the app: "ends" says that)
            send("crash", &format!("it broke: {}{at}", own().keep(&why, &[])), "", None);
            before(p);
        }));
    }

    /// The last thing it does.
    pub fn end(how: &str) {
        if PART.get().is_some() && !ENDED.swap(true, Ordering::SeqCst) {
            send(if how.is_empty() { "info" } else { "error" }, "ends", how, SINCE.get().map(|s| s.elapsed().as_millis() as u64));
        }
    }

    // ------------------------------------------------------------------ whose words

    extern "C" {
        fn memmem(hay: *const u8, n: usize, needle: *const u8, m: usize) -> *const u8;
    }

    fn within(hay: &[u8], needle: &str) -> bool {
        // SAFETY: both are whole slices, only read
        !needle.is_empty() && unsafe { !memmem(hay.as_ptr(), hay.len(), needle.as_ptr(), needle.len()).is_null() }
    }

    /// The program's own words (its read-only data, which is in memory anyway), what its pages say, and the system's error words.
    pub(super) struct Own {
        program: Vec<&'static [u8]>,
        pages: OnceLock<Vec<Vec<u8>>>,
        system: String,
    }

    pub(super) fn own() -> &'static Own {
        static O: OnceLock<Own> = OnceLock::new();
        O.get_or_init(|| {
            let exe = std::fs::read_link("/proc/self/exe").map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
            let program = maps
                .lines()
                .filter(|l| !exe.is_empty() && l.ends_with(exe.as_str()) && l.split(' ').nth(1).is_some_and(|p| p.starts_with("r-")))
                .filter_map(|l| {
                    let (a, b) = l.split(' ').next()?.split_once('-')?;
                    let (a, b) = (usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?);
                    // SAFETY: the program's own read-only pages: they stay where they are, and nobody writes them, as long as it runs
                    Some(unsafe { std::slice::from_raw_parts(a as *const u8, b.checked_sub(a)?) })
                })
                .collect();
            let system = (1..134).map(|n| std::io::Error::from_raw_os_error(n).to_string() + "\n").collect();
            Own { program, pages: OnceLock::new(), system }
        })
    }

    impl Own {
        fn has(&self, t: &str, more: &[Vec<u8>]) -> bool {
            within(self.system.as_bytes(), t) || more.iter().chain(self.pages.get().into_iter().flatten()).any(|h| within(h, t)) || self.program.iter().any(|h| within(h, t))
        }

        /// `text` as far as it's Hearth's own or the system's; `more`: what else is (a helper's source).
        pub(super) fn keep(&self, text: &str, more: &[Vec<u8>]) -> String {
            let text: String = text.split_whitespace().take(80).collect::<Vec<_>>().join(" ");
            let w: Vec<(usize, usize)> = {
                let mut v = Vec::new();
                let mut at = 0;
                for t in text.split(' ') {
                    v.push((at, at + t.len()));
                    at += t.len() + 1;
                }
                v
            };
            let mut out: Vec<String> = Vec::new();
            let mut i = 0;
            while i < w.len() {
                let mut j = i;
                while j < w.len() && self.has(&text[w[i].0..w[j].1], more) {
                    j += 1;
                }
                let run = &text[w[i].0..w[j.max(i + 1) - 1].1];
                let bare = run.trim_matches(|c: char| !c.is_alphanumeric());
                // (one short word alone can be in a program by chance; a number says how much, not who)
                let good = (j > i + 1) || (j == i + 1 && run.chars().count() > 3) || (bare.len() <= 6 && !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit() || ".,:%".contains(c)));
                if good {
                    out.push(run.into());
                } else if out.last().map(String::as_str) != Some("[…]") {
                    out.push("[…]".into());
                }
                i = j.max(i + 1);
            }
            out.join(" ")
        }
    }

    /// The app's own pages, once somebody needs them.
    pub fn pages(read: impl FnOnce() -> Vec<Vec<u8>> + Send + 'static) {
        later(move || {
            let _ = own().pages.set(read());
        });
    }

    // ------------------------------------------------------------------ saying it, beside the window

    type Job = Box<dyn FnOnce() + Send>;

    /// Done one after the other on a thread of its own, so the window never waits; too many at once, and the rest is let go.
    fn later(f: impl FnOnce() + Send + 'static) {
        static TO: OnceLock<Option<SyncSender<Job>>> = OnceLock::new();
        if !on() {
            return;
        }
        let to = TO.get_or_init(|| {
            let (to, from) = sync_channel::<Job>(200);
            std::thread::Builder::new().name("hearth-log".into()).stack_size(256 << 10).spawn(move || from.into_iter().for_each(|f| f())).ok().map(|_| to)
        });
        if let Some(to) = to {
            let _ = to.try_send(Box::new(f));
        }
    }

    /// Something was pressed: `texts` stand on it, the first of them that's Hearth's own is its name. `on`: the page it's on.
    pub fn pressed(texts: Vec<String>, page: &str) {
        let page = page.to_string();
        later(move || {
            let name = texts.iter().map(|t| t.trim()).find(|t| t.chars().any(char::is_alphabetic) && t.chars().count() < 90 && own().has(t, &[]));
            let on = if page.is_empty() { String::new() } else { format!(" on {page}") };
            send("info", &name.map_or(format!("pressed something{on}"), |n| format!("pressed: {n}{on}")), "", None);
        });
    }

    /// Something that's in Hearth's own words already.
    pub fn noted(what: String) {
        later(move || send("info", &what, "", None));
    }

    /// A switch, a choice or a slider was changed.
    pub fn changed(what: String, to: String) {
        later(move || send("info", &format!("changed: {}, to {}", own().keep(&what, &[]), own().keep(&to, &[])), "", None));
    }

    /// A message that's on the screen now. Asked for at every drawing: written when it's new, and again when it comes back after a minute.
    pub fn shown(text: &str, bad: bool) {
        static SEEN: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
        if !on() || text.trim().is_empty() {
            return;
        }
        {
            let mut g = SEEN.lock().unwrap_or_else(|e| e.into_inner());
            let m = g.get_or_insert_with(HashMap::new);
            let now = Instant::now();
            if let Some(t) = m.get_mut(text) {
                let was = std::mem::replace(t, now);
                if now.duration_since(was) < Duration::from_secs(60) {
                    return;
                }
            } else {
                if m.len() > 60 {
                    m.clear();
                }
                m.insert(text.into(), now);
            }
        }
        let text = text.to_string();
        later(move || send(if bad { "warn" } else { "info" }, &format!("the app says: {}", own().keep(&text, &[])), "", None));
    }

    /// Something the app had done by a helper or its own back: what, the helper's file (its words are Hearth's too), what went wrong (empty: it
    /// worked), how long it took.
    pub fn asked(what: String, helper: Option<String>, wrong: String, ms: u64) {
        later(move || {
            let more: Vec<Vec<u8>> = helper.and_then(|h| std::fs::read(h).ok()).filter(|b| b.len() < 4 << 20).into_iter().collect();
            if wrong.is_empty() {
                send("info", &what, "done", Some(ms));
            } else {
                send("error", &what, &own().keep(&wrong, &more), Some(ms));
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn onelog_only_hearths_own_words_are_kept() {
            let o = own();
            // (the first words are in this program, as an app's are in the app; the name is made here, so it isn't)
            // (written backwards: pieces of it would lie side by side in the program, and so be whole there)
            let back = |s: &str| s.chars().rev().collect::<String>();
            let name = back("tdo.lliw s'adlez");
            let made = format!("Couldn't open {name}: {}", std::io::Error::from_raw_os_error(28));
            assert_eq!(o.keep(&made, &[]), "Couldn't open […] No space left on device (os error 28)", "{made}");
            let helper = b"raise Fail('The printer %s is out of paper today' % n)".to_vec();
            let said = back("yadot repap fo tuo si Qamdnarg retnirp ehT");
            assert_eq!(o.keep(&said, &[helper]), "The printer […] is out of paper today");
        }

        #[test]
        fn onelog_lines_are_whole() {
            assert_eq!(js("a \"b\"\\\nc"), "\"a \\\"b\\\"\\\\ c\"");
        }
    }
}
