//! The talk key, Settings and the app reach the voice bar (`hearth-pilot bar`, which does the work) through a socket
//! of this user's own: $XDG_RUNTIME_DIR/hearth-pilot.sock, one line per command. If the bar isn't running, the first
//! command starts it.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    /// the talk key went down
    Talk,
    /// the talk key came up
    TalkEnd,
    Stop,
    /// do this (typed, or "Do it again")
    Do(String),
    /// yes or no to the ask card
    Answer(bool),
    /// new words for a message it's about to send
    Words(String),
    Numbers(bool),
    /// play this game (from the Games page), turn by turn or real time
    Play(String),
    /// the wake word was turned on or off (starts the bar if it isn't running)
    Wake,
}

pub fn parse(line: &str) -> Option<Cmd> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    Some(match head {
        "talk" => Cmd::Talk,
        "talk-end" => Cmd::TalkEnd,
        "stop" => Cmd::Stop,
        "do" if !rest.is_empty() => Cmd::Do(rest.chars().take(2000).collect()),
        "answer" => Cmd::Answer(matches!(rest, "yes" | "y" | "1")),
        "words" if !rest.is_empty() => Cmd::Words(rest.chars().take(2000).collect()),
        "numbers" => Cmd::Numbers(rest == "on"),
        "play" if !rest.is_empty() => Cmd::Play(rest.chars().take(200).collect()),
        "wake" => Cmd::Wake,
        _ => return None,
    })
}

pub fn line(c: &Cmd) -> String {
    let one = |s: &str| s.replace(['\n', '\r'], " ");
    match c {
        Cmd::Talk => "talk".into(),
        Cmd::TalkEnd => "talk-end".into(),
        Cmd::Stop => "stop".into(),
        Cmd::Do(t) => format!("do {}", one(t)),
        Cmd::Answer(y) => format!("answer {}", if *y { "yes" } else { "no" }),
        Cmd::Words(t) => format!("words {}", one(t)),
        Cmd::Numbers(on) => format!("numbers {}", if *on { "on" } else { "off" }),
        Cmd::Play(g) => format!("play {}", one(g)),
        Cmd::Wake => "wake".into(),
    }
}

pub fn path() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| {
        // SAFETY: getuid only reads the process's own user id.
        PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }))
    });
    run.join("hearth-pilot.sock")
}

fn send_once(c: &Cmd) -> std::io::Result<()> {
    let mut s = UnixStream::connect(path())?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    s.write_all(format!("{}\n", line(c)).as_bytes())
}

/// Sends a command to the bar, starting it first if it isn't running.
pub fn send(c: &Cmd) -> Result<(), String> {
    if send_once(c).is_ok() {
        return Ok(());
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    {
        use std::os::unix::process::CommandExt;
        std::process::Command::new(me)
            .arg("bar")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| format!("Hearth Pilot's bar couldn't start: {e}"))?;
    }
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        if send_once(c).is_ok() {
            return Ok(());
        }
    }
    Err("Hearth Pilot didn't start in time. Try again in a moment.".into())
}

/// Listens for commands; each one is handed to `on`. A second bar sees the first one answering and stops.
pub fn serve(on: impl Fn(Cmd) + Send + 'static) -> Result<(), String> {
    let p = path();
    if UnixStream::connect(&p).is_ok() {
        return Err("Hearth Pilot's bar is already running.".into());
    }
    let _ = std::fs::remove_file(&p);
    let l = UnixListener::bind(&p).map_err(|e| format!("the bar's socket couldn't be made: {e}"))?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    std::thread::Builder::new()
        .name("pilot-link".into())
        .spawn(move || {
            for s in l.incoming().flatten() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                for ln in BufReader::new(s).lines().map_while(Result::ok) {
                    if let Some(c) = parse(&ln) {
                        on(c);
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_reads_back_the_same() {
        for c in [Cmd::Talk, Cmd::TalkEnd, Cmd::Stop, Cmd::Do("install discord".into()), Cmd::Answer(true), Cmd::Answer(false), Cmd::Words("on at 9".into()), Cmd::Numbers(true), Cmd::Play("Balatro".into()), Cmd::Wake] {
            assert_eq!(parse(&line(&c)), Some(c.clone()));
        }
        assert_eq!(parse("do"), None);
        assert_eq!(parse("rm -rf"), None);
        assert_eq!(parse(&line(&Cmd::Do("two\nlines".into()))), Some(Cmd::Do("two lines".into())));
    }
}
