//! The graphics card's video memory around a stream (the owner's RTX 5070, Dec 11, 2026: "no property name in
//! element nvh265enc" was really the card out of memory, 11.8 of 12.2 GB, ComfyUI idle for days holding 6.9 GB plus a
//! modded Skyrim). Before the picture starts, when the card is nearly full, AI tools that are idle on this PC are asked
//! to let go of their memory: ComfyUI (POST /free, only with nothing queued) and Ollama (each loaded model unloaded
//! with keep_alive 0). Nothing that's working is stopped. When the encoder still can't start, the error says so.

use std::process::Command;

/// (used, total) in MiB from nvidia-smi, the first card.
pub fn nvidia_memory() -> Option<(u64, u64)> {
    let o = Command::new("nvidia-smi").args(["--query-gpu=memory.used,memory.total", "--format=csv,noheader,nounits"]).output().ok()?;
    if !o.status.success() {
        return None;
    }
    parse_smi(&String::from_utf8_lossy(&o.stdout))
}

pub fn parse_smi(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().next()?;
    let mut it = line.split(',').map(|x| x.trim().parse::<u64>().ok());
    let (u, t) = (it.next()??, it.next()??);
    (t > 0).then_some((u, t))
}

/// Nearly full: less than 1.5 GB free or over 88 % used.
pub fn tight(used: u64, total: u64) -> bool {
    total.saturating_sub(used) < 1536 || used * 100 > total * 88
}

fn curl(args: &[&str]) -> Option<String> {
    let o = Command::new("curl").args(["-sS", "--max-time", "3"]).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
}

/// ComfyUI with nothing running or waiting (its /queue answer).
pub fn comfy_idle(queue_json: &str) -> bool {
    let v: serde_json::Value = match serde_json::from_str(queue_json) { Ok(v) => v, Err(_) => return false };
    let empty = |k: &str| v[k].as_array().map(|a| a.is_empty()).unwrap_or(false);
    empty("queue_running") && empty("queue_pending")
}

/// Ollama's loaded models (its /api/ps answer).
pub fn ollama_loaded(ps_json: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(ps_json).ok()
        .and_then(|v| v["models"].as_array().map(|a| a.iter().filter_map(|m| m["name"].as_str().map(str::to_string)).collect()))
        .unwrap_or_default()
}

/// Asks idle AI tools to let go of the card's memory. What it did, in plain words (empty: nothing to do).
pub fn free_idle_ai() -> Vec<String> {
    let mut did = Vec::new();
    if let Some(q) = curl(&["http://127.0.0.1:8188/queue"]) {
        if comfy_idle(&q) && curl(&["-X", "POST", "-H", "Content-Type: application/json", "-d", r#"{"unload_models":true,"free_memory":true}"#, "http://127.0.0.1:8188/free"]).is_some() {
            did.push("ComfyUI let go of its models (it was idle)".to_string());
        }
    }
    if let Some(ps) = curl(&["http://127.0.0.1:11434/api/ps"]) {
        for m in ollama_loaded(&ps) {
            let body = serde_json::json!({"model": m, "keep_alive": 0}).to_string();
            if curl(&["-X", "POST", "-d", &body, "http://127.0.0.1:11434/api/generate"]).is_some() {
                did.push(format!("Ollama unloaded {m}"));
            }
        }
    }
    did
}

/// The words for an encoder that wouldn't start: the card's memory when that's the cause.
pub fn explain(err: &str, mem: Option<(u64, u64)>) -> String {
    match mem {
        Some((u, t)) if tight(u, t) => format!(
            "The graphics card is out of video memory ({:.1} of {:.1} GB used), so the picture's encoder couldn't start. Close a game or an AI tool that's holding it (ComfyUI, Ollama), then Try again",
            u as f64 / 1024.0, t as f64 / 1024.0),
        _ => err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owners_full_card_is_named_plainly() {
        let m = parse_smi("12083, 12227\n");
        assert_eq!(m, Some((12083, 12227)));
        assert!(tight(12083, 12227));
        assert!(!tight(4000, 12227));
        let s = explain("The picture's encoder couldn't be set up (no property \"name\" in element \"nvh265enc\")", m);
        assert!(s.starts_with("The graphics card is out of video memory (11.8 of 11.9 GB used)"), "{s}");
        assert_eq!(explain("x", Some((4000, 12227))), "x");
    }

    #[test]
    fn only_idle_ai_is_asked() {
        assert!(comfy_idle(r#"{"queue_running": [], "queue_pending": []}"#));
        assert!(!comfy_idle(r#"{"queue_running": [[1]], "queue_pending": []}"#));
        assert!(!comfy_idle("not json"));
        assert_eq!(ollama_loaded(r#"{"models": [{"name": "llama3:8b"}, {"name": "qwen2.5:7b"}]}"#), vec!["llama3:8b", "qwen2.5:7b"]);
        assert!(ollama_loaded("{}").is_empty());
    }
}
