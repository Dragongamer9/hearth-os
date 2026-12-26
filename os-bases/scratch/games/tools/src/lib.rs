//! hearth-steam's parts: downloads that must match their recorded checksum, and saying how far it is.
//! Downloads go through the system's curl, checksums through sha256sum: one set of certificates, nothing of our own.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// One line for whoever shows it (the Hearth Store's page), as JSON: {"percent": 40, "text": "..."}. Nobody reading any more (the
/// Store was closed) stops nothing: println! would end the program there, with Steam half set up.
pub fn progress(percent: u32, text: &str) {
    let mut o = std::io::stdout();
    let _ = writeln!(o, "{{\"percent\": {percent}, \"text\": \"{}\"}}", escape(text)).and_then(|_| o.flush());
}

pub fn escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 32 => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// Downloads `url` to `to`, going on from where an earlier try stopped, and checks it. The error is in plain words. `far`: told how
/// many bytes are here, while it goes.
pub fn download(url: &str, to: &Path, sha256: &str, what: &str, far: impl Fn(u64)) -> Result<(), String> {
    if sha256_of(to).as_deref() == Some(sha256) {
        return Ok(());
    }
    let part = to.with_extension("part");
    let mut curl = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--retry", "3", "--connect-timeout", "30", "-C", "-", "-o"])
        .arg(&part)
        .arg(url)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{what} can't be downloaded: this system has no curl ({e})"))?;
    let mut said = 0;
    let ended = loop {
        match curl.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {}
            Err(e) => return Err(format!("{what}'s download stopped ({e}). Try again.")),
        }
        let here = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if here != said {
            said = here;
            far(here);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    if !ended.success() {
        return Err(match ended.code() {
            Some(23) => format!("{what} couldn't be saved: there isn't enough space on this PC. Free some up, then try again."),
            // A server that can't go on from the middle: what's here is dropped, so the next try starts over.
            Some(33 | 36) => {
                let _ = std::fs::remove_file(&part);
                format!("{what}'s download couldn't go on from where it stopped. Try again.")
            }
            Some(22) => format!("Valve's server doesn't have {what}'s download right now. Try again later."),
            _ => format!("{what} couldn't be downloaded. Check that you're online, then try again."),
        });
    }
    match sha256_of(&part) {
        Some(got) if got == sha256 => std::fs::rename(&part, to).map_err(|e| format!("{what} couldn't be saved: {e}")),
        got => {
            // Not what was recorded: never used, and never gone on with.
            let _ = std::fs::remove_file(&part);
            Err(format!(
                "{what}'s download isn't the file Hearth checked, so it wasn't used. Try again later. (got {})",
                got.unwrap_or_default()
            ))
        }
    }
}

pub fn sha256_of(p: &Path) -> Option<String> {
    if !p.is_file() {
        return None;
    }
    let o = Command::new("sha256sum").arg(p).output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout).trim_start_matches('\\').split_whitespace().next()?.to_string();
    (o.status.success() && t.len() == 64).then_some(t)
}

/// Writes a small file whole, or not at all.
pub fn write_whole(p: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("hearth-tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&tmp, p)
}

/// "name = value" lines (games/versions.conf): the value of `key`.
pub fn setting(text: &str, key: &str) -> Option<String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()))
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_and_comments_passed_over() {
        let t = "# steam.url = no\nsteam.url = https://a/b\nsteam.sha256 =\n";
        assert_eq!(setting(t, "steam.url").as_deref(), Some("https://a/b"));
        assert_eq!(setting(t, "steam.sha256"), None);
    }

    #[test]
    fn progress_text_stays_one_line_of_json() {
        assert_eq!(escape("a \"b\"\n\\"), "a \\\"b\\\"\\n\\\\");
    }

    #[test]
    fn a_download_that_isnt_the_recorded_one_is_thrown_away() {
        let d = std::env::temp_dir().join(format!("hearth-dl-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("x.bin");
        std::fs::write(&f, "hello").unwrap();
        // already there and right: nothing is downloaded (the address isn't one)
        let right = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(download("https://invalid.invalid/x", &f, right, "x", |_| {}).is_ok());
        assert!(download("https://invalid.invalid/x", &d.join("y.bin"), right, "y", |_| {}).is_err());
        assert!(!d.join("y.bin").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
