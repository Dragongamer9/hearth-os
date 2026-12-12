//! The three AIs Trivet puts in its spots, each its own web chat (claude.ai, chatgpt.com, grok.com) with its own web
//! profile on this PC (~/.local/share/hearth-trivet/profiles/<id>: the sign-in stays there, never with Trivet), and
//! the page readers that find each page's message box and answers (readers.json, plus what Show me the box saved).

use serde_json::{json, Value};

pub const IDS: [&str; 3] = ["claude", "chatgpt", "grok"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    pub id: &'static str,
    pub name: &'static str,
    pub host: &'static str,
    pub home: &'static str,
    pub new_chat: &'static str,
    /// the mark drawn beside its name (its own colours are in the page's CSS)
    pub mark: &'static str,
}

pub const SITES: [Site; 3] = [
    Site { id: "claude", name: "Claude", host: "claude.ai", home: "https://claude.ai/", new_chat: "https://claude.ai/new", mark: "✳" },
    Site { id: "chatgpt", name: "ChatGPT", host: "chatgpt.com", home: "https://chatgpt.com/", new_chat: "https://chatgpt.com/", mark: "◎" },
    Site { id: "grok", name: "Grok", host: "grok.com", home: "https://grok.com/", new_chat: "https://grok.com/", mark: "⁄" },
];

pub fn site(id: &str) -> Option<&'static Site> {
    SITES.iter().find(|s| s.id == id)
}

/// A site by the name an AI wrote ("ChatGPT", "chat gpt", "Grok", "claude").
pub fn by_name(name: &str) -> Option<&'static Site> {
    let n: String = name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if n.is_empty() {
        return None;
    }
    SITES.iter().find(|s| n == s.id || n == s.name.to_lowercase() || (s.id == "chatgpt" && (n == "gpt" || n == "openai")) || (s.id == "grok" && n == "grokbot"))
}

/// Where a site's page is: its real address, or CI's stand-in (HEARTH_TRIVET_SITES={"claude": "http://…"}).
pub fn address(id: &str, new_chat: bool) -> String {
    if let Some(v) = stand_ins().get(id).and_then(|v| v.as_str()) {
        return v.to_string();
    }
    site(id).map(|s| if new_chat { s.new_chat } else { s.home }).unwrap_or("about:blank").to_string()
}

fn stand_ins() -> Value {
    std::env::var("HEARTH_TRIVET_SITES").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// Is `url` this site's own page (or its stand-in)? Only then is what the page's script says used.
pub fn page_is(id: &str, url: &str) -> bool {
    if let Some(v) = stand_ins().get(id).and_then(|v| v.as_str()) {
        if let Some(root) = v.find("://").and_then(|i| v[i + 3..].find('/').map(|j| &v[..i + 3 + j])) {
            return url.starts_with(root);
        }
    }
    let Some(s) = site(id) else { return false };
    let rest = match url.strip_prefix("https://") {
        Some(r) => r,
        None => return false,
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host == s.host || host.ends_with(&format!(".{}", s.host))
}

/// The browser name a site's page is opened with. chatgpt.com's sign-in (auth.openai.com, behind Cloudflare's check)
/// sat forever on WebKitGTK's bare name, which carries no browser version (the owner, Dec 12, 2026: "gpts is freezing
/// and not letting me signin"); it gets the same name GNOME Web (also WebKitGTK) sends. Claude and Grok sign in fine
/// as they are, so they keep the default.
pub fn agent(id: &str) -> Option<&'static str> {
    match id {
        "chatgpt" => Some("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"),
        _ => None,
    }
}

/// How long a sign-in may sit with nothing happening before Trivet says it's stuck and offers a way out (red flag 20).
pub const SIGNIN_STUCK_MS: i64 = 90_000;
/// How long a page may sit loading before Trivet says so.
pub const LOAD_STUCK_MS: i64 = 30_000;

/// Is a spot's sign-in stuck? Signing in for longer than SIGNIN_STUCK_MS without being signed in, or its page loading
/// for longer than LOAD_STUCK_MS.
pub fn signin_stuck(signing: bool, signed: Option<bool>, signing_at: i64, loading: bool, loading_at: i64, now: i64) -> bool {
    if signed == Some(true) {
        return false;
    }
    let slow_load = loading && loading_at > 0 && now - loading_at > LOAD_STUCK_MS;
    let slow_signin = signing && signing_at > 0 && now - signing_at > SIGNIN_STUCK_MS;
    slow_load || slow_signin
}

/// The page readers: the built-in lists, with what Show me the box saved for a site put first.
pub fn readers(saved: &Value) -> Value {
    let mut r: Value = serde_json::from_str(include_str!("readers.json")).unwrap_or_else(|_| json!({"sites": {}}));
    for id in IDS {
        if let Some(sel) = saved.get(id).and_then(|x| x.get("box")).and_then(|b| b.as_str()).filter(|b| !b.is_empty() && b.len() < 400) {
            if let Some(list) = r["sites"][id]["box"].as_array_mut() {
                list.insert(0, json!(sel));
            }
        }
    }
    r
}

/// The built-in readers' number (shown in Settings next to each site).
pub fn readers_serial() -> i64 {
    serde_json::from_str::<Value>(include_str!("readers.json")).ok().and_then(|v| v["serial"].as_i64()).unwrap_or(0)
}

/// ~/.local/share/hearth-trivet/profiles/<id>: the site's own cookies and storage (its sign-in).
pub fn profile(id: &str) -> std::path::PathBuf {
    crate::data_dir().join("profiles").join(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_ais_write() {
        assert_eq!(by_name("ChatGPT").map(|s| s.id), Some("chatgpt"));
        assert_eq!(by_name("chat gpt").map(|s| s.id), Some("chatgpt"));
        assert_eq!(by_name("Grok").map(|s| s.id), Some("grok"));
        assert_eq!(by_name("**Claude**").map(|s| s.id), Some("claude"));
        assert_eq!(by_name("Gemini"), None);
        assert_eq!(by_name(""), None);
    }

    #[test]
    fn only_the_sites_own_pages_count() {
        assert!(page_is("claude", "https://claude.ai/chat/abc"));
        assert!(page_is("chatgpt", "https://chatgpt.com/c/1"));
        assert!(!page_is("chatgpt", "https://chatgpt.com.evil.example/"));
        assert!(!page_is("grok", "http://grok.com/"));
        assert!(!page_is("grok", "https://claude.ai/"));
    }

    // The owner, Dec 12, 2026: ChatGPT's sign-in froze while Claude's and Grok's worked.
    #[test]
    fn chatgpt_signs_in_with_a_real_browser_name() {
        let a = agent("chatgpt").expect("chatgpt gets a browser name");
        assert!(a.contains("Version/") && a.contains("Safari/") && a.contains("AppleWebKit/"), "{a}");
        assert_eq!(agent("claude"), None);
        assert_eq!(agent("grok"), None);
    }

    #[test]
    fn a_sign_in_that_sits_says_so() {
        let t = 1_000_000;
        assert!(!signin_stuck(true, Some(false), t, false, 0, t + 10_000));
        assert!(signin_stuck(true, Some(false), t, false, 0, t + SIGNIN_STUCK_MS + 1));
        assert!(signin_stuck(true, None, t, false, 0, t + SIGNIN_STUCK_MS + 1));
        assert!(!signin_stuck(true, Some(true), t, false, 0, t + SIGNIN_STUCK_MS + 1));
        assert!(!signin_stuck(false, Some(false), t, false, 0, t + SIGNIN_STUCK_MS + 1));
        assert!(signin_stuck(false, None, 0, true, t, t + LOAD_STUCK_MS + 1));
        assert!(!signin_stuck(false, None, 0, true, t, t + 5_000));
    }

    #[test]
    fn every_site_has_every_reader() {
        let r = readers(&json!({"chatgpt": {"box": "div#mine"}}));
        for id in IDS {
            for k in ["box", "send", "stop", "user", "answer", "signedOut", "topBar", "limit"] {
                assert!(r["sites"][id][k].as_array().map(|a| !a.is_empty()).unwrap_or(false), "{id} {k}");
            }
        }
        assert_eq!(r["sites"]["chatgpt"]["box"][0], "div#mine");
        assert!(readers_serial() >= 1);
    }
}
