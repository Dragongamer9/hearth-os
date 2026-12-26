//! Hearing (whisper.cpp, set up by Hearth Listen: the same program and models, hosts/hearth-ui/apps/listen/src/whisper.rs) and
//! speaking (the voices Voice Studio has: Kokoro's when it knows the language, else Voice Studio's own). Both on this PC. A
//! recording lives in memory only, and is gone once it's words.

use super::{data_dir, http, no, run_dir, runs, text, tied, which};
use serde_json::{json, Value};
use std::io::BufRead;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

const LONGEST: Duration = Duration::from_secs(60);

fn listen_dir() -> PathBuf {
    std::env::var_os("HEARTH_LISTEN_DATA").map(PathBuf::from).unwrap_or_else(|| data_dir().join("hearth/listen"))
}
fn whisper() -> Option<PathBuf> {
    Some(listen_dir().join("bin/whisper-cli")).filter(|p| runs(p)).or_else(|| which("whisper-cli")).or_else(|| which("whisper-cpp"))
}
/// The quickest of the models you have that hears well.
fn model() -> Option<PathBuf> {
    ["small", "large-v3-turbo-q5_0", "large-v3-turbo", "base", "medium", "large-v3", "tiny"].iter().map(|m| listen_dir().join(format!("models/ggml-{m}.bin"))).find(|p| p.is_file())
}
/// "" when it can hear, else what's missing.
pub fn why_not_hear() -> &'static str {
    if whisper().is_none() {
        "Set up listening in Hearth Listen first"
    } else if model().is_none() {
        "Get a model in Hearth Listen first"
    } else if which("pw-record").is_none() {
        "This PC has nothing to record with"
    } else {
        ""
    }
}

/// A recording or a voice left by one that was stopped before it could tidy up.
fn sweep() {
    for f in std::fs::read_dir(run_dir()).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if n.starts_with("heard-") || n.starts_with("said-") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// Listens until "stop" comes in (or a minute is up), then says what it heard. Standard input closing throws it away.
pub fn hear(lang: &str) -> Value {
    let why = why_not_hear();
    let (Some(cli), Some(model), "") = (whisper(), model(), why) else { return json!({ "ok": false, "missing": "listen", "error": why }) };
    let base = run_dir().join(format!("heard-{}", std::process::id()));
    let (wav, out) = (base.with_extension("wav"), base.with_extension("json"));
    sweep();
    let r = (|| -> Result<String, &'static str> {
        let mut rec = tied("pw-record").args(["--rate", "16000", "--channels", "1", "--format", "s16"]).arg(&wav).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "The microphone couldn't be opened.")?;
        super::line(&json!({ "listening": true }));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut l = String::new();
            let n = std::io::stdin().lock().read_line(&mut l).unwrap_or(0);
            let _ = tx.send(n > 0);
        });
        let keep = rx.recv_timeout(LONGEST).unwrap_or(true);
        unsafe { libc::kill(rec.id() as i32, libc::SIGINT) };      // it finishes its file
        let _ = rec.wait();
        if !keep {
            return Err("");
        }
        if std::fs::metadata(&wav).map(|m| m.len()).unwrap_or(0) < 16_000 {
            return Err("Nothing was heard. Is the microphone on?");
        }
        super::line(&json!({ "working": true }));
        let lang = if lang.len() == 2 && lang.chars().all(|c| c.is_ascii_lowercase()) { lang } else { "auto" };
        let ok = tied(cli).arg("-m").arg(model).arg("-f").arg(&wav).args(["-l", lang, "-np", "-oj", "-of"]).arg(&base).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        let v: Value = std::fs::read(&out).ok().and_then(|b| serde_json::from_str(&String::from_utf8_lossy(&b)).ok()).unwrap_or_default();
        if !ok {
            return Err("It couldn't be turned into words. Try again.");
        }
        Ok(words(&v))
    })();
    let _ = std::fs::remove_file(&wav);
    let _ = std::fs::remove_file(&out);
    match r {
        Ok(t) if t.is_empty() => no("Nothing was heard. Is the microphone on?"),
        Ok(t) => json!({ "ok": true, "text": t }),
        Err("") => json!({ "ok": true, "text": "", "dropped": true }),
        Err(e) => no(e),
    }
}
fn words(v: &Value) -> String {
    let l = v["transcription"].as_array().cloned().unwrap_or_default();
    let t: Vec<String> = l.iter().filter_map(|s| s["text"].as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !(s.starts_with('[') && s.ends_with(']'))).collect();
    t.join(" ")
}

// ------------------------------------------------------------------ out loud

fn here(port: u16, var: &str) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, std::env::var(var).ok().and_then(|p| p.parse().ok()).unwrap_or(port)))
}
fn kokoro() -> Vec<String> {
    let r = http::ask("GET", here(8880, "HEARTH_SIDE_KOKORO_PORT"), "/v1/audio/voices", &[], None, Duration::from_millis(700), Duration::from_secs(2));
    let v = r.map(|r| r.json()).unwrap_or_default();
    v["voices"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().or_else(|| x["id"].as_str()).map(String::from)).collect()).unwrap_or_default()
}
/// Voice Studio's own key for this PC's apps, only ever sent to it.
fn studio() -> Option<(SocketAddr, String)> {
    let at = here(8890, "HEARTH_VOICE_STUDIO_PORT");
    std::net::TcpStream::connect_timeout(&at, Duration::from_millis(500)).ok()?;
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".local/state"));
    let v = super::json_file(&state.join("nimbus/voice-studio-web.json"));
    v["key"].as_str().filter(|k| !k.is_empty()).map(|k| (at, k.to_string()))
}
/// Kokoro names a voice by its language: af_heart is an American woman's, ef_dora a Spanish one's.
fn voice_for<'a>(have: &'a [String], lang: &str) -> Option<&'a String> {
    let first: &[char] = match lang { "en" => &['a', 'b'], "es" => &['e'], "fr" => &['f'], "hi" => &['h'], "it" => &['i'], "ja" => &['j'], "pt" => &['p'], "zh" => &['z'], _ => return None };
    let fits = |v: &&String| v.starts_with(first) && v.as_bytes().get(2) == Some(&b'_');
    have.iter().find(|v| *v == "af_heart" && lang == "en").or_else(|| have.iter().find(fits))
}
/// The languages it can say right now; "*": any (Voice Studio).
pub fn voices() -> Value {
    if studio().is_some() {
        return json!(["*"]);
    }
    let have = kokoro();
    json!(super::talk::LANGS.iter().filter(|l| voice_for(&have, l.0).is_some()).map(|l| l.0).collect::<Vec<_>>())
}
pub fn say(v: &Value) -> Value {
    let (t, lang) = (text(v, "text"), text(v, "lang"));
    if t.is_empty() {
        return no("There's nothing to read out.");
    }
    let limit = Duration::from_secs(120);
    let have = kokoro();
    let sound = if let Some(voice) = voice_for(&have, &lang) {
        let b = json!({ "model": "kokoro", "input": t, "voice": voice, "response_format": "wav" }).to_string();
        http::ask("POST", here(8880, "HEARTH_SIDE_KOKORO_PORT"), "/v1/audio/speech", &[], Some(b.as_bytes()), Duration::from_secs(2), limit)
    } else if let Some((at, key)) = studio() {
        let b = json!({ "input": t, "voice": "", "language": lang, "response_format": "wav" }).to_string();
        http::ask("POST", at, "/v1/audio/speech", &[("Authorization", format!("Bearer {key}").as_str())], Some(b.as_bytes()), Duration::from_secs(2), limit)
    } else {
        let why = if have.is_empty() { "Reading out loud uses the voices on this PC, and they aren't on." } else { "None of the voices on this PC speaks that language. Voice Studio's do." };
        return json!({ "ok": false, "off": true, "error": why });
    };
    let Some(wav) = sound.ok().filter(|r| r.status == 200 && r.body.starts_with(b"RIFF")).map(|r| r.body) else { return no("The voice didn't answer. Try again.") };
    sweep();
    let f = run_dir().join(format!("said-{}.wav", std::process::id()));
    let ok = std::fs::write(&f, wav).is_ok();
    super::line(&json!({ "speaking": true }));
    let played = ok && tied("pw-play").arg(&f).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    let _ = std::fs::remove_file(&f);
    if played { json!({ "ok": true }) } else { no("The sound couldn't be played.") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_voice_that_speaks_it() {
        let have: Vec<String> = ["am_adam", "af_heart", "ef_dora", "ff_siwis"].iter().map(|s| s.to_string()).collect();
        assert_eq!(voice_for(&have, "en").unwrap(), "af_heart");
        assert_eq!(voice_for(&have, "es").unwrap(), "ef_dora");
        assert!(voice_for(&have, "de").is_none());
        assert!(voice_for(&have, "ja").is_none());
    }
    #[test]
    fn only_what_was_said() {
        assert_eq!(words(&json!({"transcription": [{"text": " Can you"}, {"text": " [BLANK_AUDIO]"}, {"text": " help?"}]})), "Can you help?");
    }
}
