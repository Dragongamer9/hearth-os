//! Downloads for updates, over whatever network there is: one that's slow, stops for a while, cuts off or gives an error for a
//! moment. What arrived is kept and gone on with, also after a restart; it gives up when nothing more arrives, and says so.
//! Whether a file is the right one is the caller's to check (its SHA-256, from the signed list).

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Tries in a row in which nothing arrived before it gives up, and how long to wait after each.
const WAITS: [u64; 5] = [1, 2, 5, 10, 20];

type R<T> = Result<T, String>;

/// What to do after curl ended.
#[derive(Debug, PartialEq)]
enum Next {
    Done,
    /// Go on from what's there.
    More,
    /// What's there is no use: from the beginning.
    Over,
    Stop(String),
}

/// `code`: curl's; `http`: the server's last answer; `had` and `have`: the file's size before and after; `size`: what it has to be.
fn next(code: i32, http: u32, have: u64, size: u64) -> Next {
    match (code, http) {
        _ if have > size => Next::Over,
        _ if have == size && size > 0 => Next::Done,
        // the server can't go on from the middle, or has another file there now
        (33 | 36, _) | (_, 416) => Next::Over,
        (22, 408 | 425 | 429 | 500..=599) => Next::More,
        (22, h) => Next::Stop(format!("the server doesn't have it (error {h})")),
        // A certificate that isn't the server's: a sign-in page of a hotel's Wi-Fi, or somebody in between. Waiting won't help.
        (63, _) => Next::Stop("the file isn't the size the Store's list says".into()),
        (60 | 51 | 58 | 77, _) => Next::Stop("the connection isn't secure (on a hotel's or a train's Wi-Fi, sign in to it in a browser first; also check the PC's date)".into()),
        (23, _) => Next::Stop("it can't be written to the disk (is the disk full?)".into()),
        // ended early without an error, or any trouble on the way
        _ => Next::More,
    }
}

fn length(f: &Path) -> u64 {
    std::fs::metadata(f).map(|m| m.len()).unwrap_or(0)
}

/// Gets `url` into `to`, which may already have its beginning. `at` hears how many bytes are there.
pub fn get(url: &str, to: &Path, size: u64, mut at: impl FnMut(u64)) -> R<()> {
    if !url.starts_with("https://") {
        return Err("only https downloads".into());
    }
    let mut idle = 0;
    loop {
        let had = length(to);
        let mut c = Command::new("curl")
            // (--speed-*: a connection that's there but gives nothing for half a minute has stopped)
            .args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30", "-C", "-", "--max-filesize", &(size + 1).to_string(), "-w", "%{http_code}", "-o"])
            .arg(to)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("couldn't start the download: {e}"))?;
        let status = loop {
            match c.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => {
                    std::thread::sleep(Duration::from_millis(300));
                    at(length(to));
                }
                Err(e) => return Err(format!("couldn't start the download: {e}")),
            }
        };
        let mut said = String::new();
        if let Some(mut o) = c.stdout.take() {
            let _ = std::io::Read::read_to_string(&mut o, &mut said);
        }
        let have = length(to);
        at(have);
        match next(status.code().unwrap_or(-1), said.trim().parse().unwrap_or(0), have, size) {
            Next::Done => return Ok(()),
            Next::Stop(e) => return Err(e),
            Next::Over => {
                let _ = std::fs::remove_file(to);
                idle += 1;
            }
            Next::More => idle = if have > had { 0 } else { idle + 1 },
        }
        if idle > WAITS.len() {
            return Err("nothing more arrives: check the internet connection and try again (what arrived is kept)".into());
        }
        if idle > 0 {
            std::thread::sleep(Duration::from_secs(WAITS[idle - 1]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_happens_after_each_kind_of_trouble() {
        assert_eq!(next(0, 200, 100, 100), Next::Done);
        assert_eq!(next(18, 200, 40, 100), Next::More, "cut off");
        assert_eq!(next(28, 206, 40, 100), Next::More, "stopped giving anything");
        assert_eq!(next(6, 0, 0, 100), Next::More, "no network at all, for now");
        assert_eq!(next(0, 200, 40, 100), Next::More, "ended early without a word");
        assert_eq!(next(22, 503, 40, 100), Next::More);
        assert!(matches!(next(22, 404, 0, 100), Next::Stop(_)));
        assert_eq!(next(33, 200, 40, 100), Next::Over);
        assert_eq!(next(22, 416, 40, 100), Next::Over);
        assert_eq!(next(0, 200, 140, 100), Next::Over, "another file than the list says");
        assert!(matches!(next(60, 0, 0, 100), Next::Stop(_)));
        assert!(matches!(next(23, 200, 40, 100), Next::Stop(_)));
        assert!(get("http://x/y", Path::new("/nowhere"), 1, |_| {}).is_err());
    }
}
