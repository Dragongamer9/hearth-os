//! LoversLab files downloaded by Hearth itself, with your own LoversLab sign-in, the way Nexus Mods Premium files
//! are (the owner, Dec 10, 2026: "LOVERS LAB MODS download bythemself like Nexus mods ones does for premium users").
//!
//! LoversLab is an Invision Community site with no public download API for apps (its OAuth "downloads" API needs a
//! client LoversLab's admins make; accounts.rs keeps that path for when Hearth has one). So Hearth does what your
//! browser does, with your own sign-in:
//!
//! 1. **Signing in**, once, either here (your name or email and password, sent to LoversLab's own sign-in form once and
//!    never kept), or by taking the sign-in Hearth Browser already has (you signed in on loverslab.com there, "Remember
//!    me" ticked; only LoversLab's own `ips4_*` cookies are read from the browser's cookie file). What's kept is only
//!    LoversLab's sign-in cookies, in ~/.config/nimbus/loverslab-session.json, readable by you only (mode 600).
//! 2. **A file page** (`/files/file/<id>-<name>/`): its download list (`?do=download`) is read for the files and their
//!    links (each carries the page's csrfKey). One file goes straight in the queue; several ask which (a modlist asks
//!    for its file by name).
//! 3. **The file**: its link answers with a redirect to the file. Files LoversLab keeps elsewhere (MEGA, Google Drive,
//!    MediaFire...) are said plainly with their link to open; Hearth never pretends to fetch them.
//! 4. **Signed out** (the sign-in ran out, or you signed out on the site): LoversLab sends its sign-in page; Hearth says
//!    "Sign in to LoversLab again" and keeps nothing it can't use. Cloudflare's "checking your browser" page is said as
//!    such, with the page to open in the browser.
//!
//! Every request goes through curl with the address, cookies and form on its standard input (never its command line),
//! one page or file at a time, only when you (or a modlist you started) asked for that file.

use crate::util;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const SITE: &str = "https://www.loverslab.com";
pub const LOGIN_PAGE: &str = "https://www.loverslab.com/login/";
/// Pages are never bigger than this; anything bigger is a file, not a page.
const PAGE_MAX: u64 = 8 * 1024 * 1024;

// ------------------------------------------------------------------ the sign-in

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub cookies: Vec<(String, String)>,
    pub name: String,
    pub member: u64,
    /// "here" (name and password in Hearth) or "browser" (taken from Hearth Browser)
    pub how: String,
    pub since: u64,
    /// LoversLab answered with its sign-in page: the cookies don't work anymore.
    pub expired: bool,
}

fn session_file() -> PathBuf { util::config_dir().join("loverslab-session.json") }

pub fn session_to_json(s: &Session) -> Value {
    // a list, in order (a JSON object's keys would come back sorted)
    json!({"cookies": s.cookies, "name": s.name, "member": s.member, "how": s.how, "signedIn": s.since, "expired": s.expired})
}
pub fn session_from_json(v: &Value) -> Option<Session> {
    let cookies = usable_cookies(v["cookies"].as_array()?.iter().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_str()?.to_string()))));
    if !has_sign_in(&cookies) { return None; }
    Some(Session { cookies, name: v["name"].as_str().unwrap_or("").to_string(), member: v["member"].as_u64().unwrap_or(0), how: v["how"].as_str().unwrap_or("").to_string(),
                   since: v["signedIn"].as_u64().unwrap_or(0), expired: v["expired"] == true })
}
/// The kept sign-in (even one that ran out: the page says "Sign in again").
pub fn session() -> Option<Session> { session_from_json(&util::read_json(&session_file())) }
pub fn signed_in() -> bool { session().map(|s| !s.expired).unwrap_or(false) }
fn keep(s: &Session) -> Result<(), String> { crate::accounts::write_secret(&session_file(), &session_to_json(s)) }
/// Signing out: the kept sign-in is deleted (and any half-written copy of it), and the last check forgotten.
pub fn sign_out() {
    remove_session(&session_file());
    *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = (0, String::new());
}
pub fn remove_session(f: &Path) {
    let _ = std::fs::remove_file(f);
    let (Some(dir), Some(name)) = (f.parent(), f.file_name().map(|n| n.to_string_lossy().to_string())) else { return };
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with(&format!(".{name}.")) && n.ends_with(".tmp") { let _ = std::fs::remove_file(e.path()); }
        }
    }
}
fn mark_expired() {
    if let Some(mut s) = session() { if !s.expired { s.expired = true; let _ = keep(&s); } }
    *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = (util::now_ms(), "out".into());
}

// ------------------------------------------------------------------ is the sign-in still good? (asked live)

/// The last live check of the kept sign-in: (when, "ok" | "out" | "unsure: why"). Never saved: a new start asks again.
static CHECKED: Mutex<(u64, String)> = Mutex::new((0, String::new()));
/// How long a check counts before LoversLab is asked again.
const CHECK_FOR_MS: u64 = 2 * 60_000;

/// "Check again": the next check asks LoversLab whatever the last one said.
pub fn forget_check() { *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = (0, String::new()); }

/// What a check of LoversLab's front page with the kept cookies says: "ok", "out", or "unsure: why".
pub fn verdict(r: Result<(u16, &str, &str), &str>) -> String {
    match r {
        Err(e) => format!("unsure: {e}"),
        Ok((status, url, body)) => match page_kind(status, url, body) {
            PageKind::SignedIn => "ok".into(),
            PageKind::SignedOut => "out".into(),
            PageKind::Blocked => "unsure: LoversLab is checking visitors right now (Cloudflare), so Hearth can't tell.".into(),
            PageKind::Unknown => format!("unsure: LoversLab answered with something Hearth didn't expect ({status})."),
        },
    }
}

/// Asks LoversLab now whether the kept sign-in still works (its front page, with your sign-in cookies), at most every
/// two minutes. A sign-in that ran out is marked so ("Sign in again"); one that can't be checked says so.
pub fn check() -> Value {
    let Some(mut s) = session() else { return status() };
    {
        let c = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
        if !c.1.is_empty() && util::now_ms().saturating_sub(c.0) < CHECK_FOR_MS { drop(c); return status(); }
    }
    let r = request(&format!("{SITE}/"), &s.cookies, None);
    let v = verdict(r.as_ref().map(|r| (r.status, if r.location.is_empty() { r.final_url.as_str() } else { r.location.as_str() }, r.body.as_str())).map_err(|e| e.as_str()));
    match v.as_str() {
        "out" => { if !s.expired { s.expired = true; let _ = keep(&s); } }
        "ok" => {
            // signed in again in the meantime (Hearth Browser's sign-in renewed the same cookies): good again
            if let Ok(r) = &r {
                if let Some(n) = display_name(&r.body) { s.name = n; }
                let fresh = usable_cookies(s.cookies.clone().into_iter().chain(r.set_cookies.clone()));
                if has_sign_in(&fresh) { s.cookies = fresh; }
            }
            s.expired = false;
            if Some(&s) != session().as_ref() { let _ = keep(&s); }
        }
        _ => {}
    }
    *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = (util::now_ms(), v);
    status()
}

/// Only LoversLab's own sign-in cookies (`ips4_…`), with values that can go in a Cookie header as they are.
pub fn usable_cookies(it: impl IntoIterator<Item = (String, String)>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (k, v) in it {
        let ok_name = k.starts_with("ips4_") && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let ok_value = !v.is_empty() && v != "deleted" && v.chars().all(|c| c.is_ascii_graphic() && c != ';' && c != ',' && c != '"' && c != '\\');
        if !(ok_name && ok_value) { continue; }
        if let Some(x) = out.iter_mut().find(|x| x.0 == k) { x.1 = v; } else { out.push((k, v)); }
    }
    out
}
/// A signed-in member's cookies: a member id above 0 and the "remember me" key (or a running session).
pub fn has_sign_in(c: &[(String, String)]) -> bool {
    let get = |n: &str| c.iter().find(|x| x.0 == n).map(|x| x.1.as_str()).unwrap_or("");
    get("ips4_member_id").parse::<u64>().map(|m| m > 0).unwrap_or(false) && (!get("ips4_login_key").is_empty() || !get("ips4_IPSSessionFront").is_empty())
}
pub fn cookie_header(c: &[(String, String)]) -> String { c.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ") }
fn member_of(c: &[(String, String)]) -> u64 { c.iter().find(|x| x.0 == "ips4_member_id").and_then(|x| x.1.parse().ok()).unwrap_or(0) }

/// The cookie a Set-Cookie line sets (name, value), or None for one being taken away.
pub fn set_cookie_pair(line: &str) -> Option<(String, String)> {
    let first = line.split(';').next()?.trim();
    let (k, v) = first.split_once('=')?;
    let attrs = line.to_ascii_lowercase();
    if attrs.contains("max-age=0") || attrs.contains("expires=thu, 01-jan-1970") || attrs.contains("expires=thu, 01 jan 1970") { return None; }
    Some((k.trim().to_string(), v.trim().trim_matches('"').to_string()))
}

// ------------------------------------------------------------------ what a page says (tested with recorded pages)

pub fn unescape(s: &str) -> String {
    s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#039;", "'").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&middot;", "·").replace("&#x2F;", "/")
}
/// Text without its tags, spaces squeezed.
pub fn text_of(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c { '<' => { inside = true; out.push(' '); } '>' => inside = false, c if !inside => out.push(c), _ => {} }
    }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The page's csrfKey (Invision puts it in its settings, in forms and in every action link).
pub fn csrf_key(html: &str) -> Option<String> {
    let valid = |k: &str| -> Option<String> { let k = k.trim(); if k.len() >= 8 && k.len() <= 64 && k.chars().all(|c| c.is_ascii_alphanumeric()) { Some(k.to_string()) } else { None } };
    for pat in ["csrfKey: \"", "csrfKey:\"", "'csrfKey', \"", "\"csrfKey\":\"", "name=\"csrfKey\" value=\""] {
        if let Some(i) = html.find(pat) {
            let rest = &html[i + pat.len()..];
            if let Some(k) = rest.split(['"', '\'']).next().and_then(valid) { return Some(k); }
        }
    }
    for pat in ["csrfKey=", "csrfKey%3D"] {
        let mut from = 0;
        while let Some(i) = html[from..].find(pat) {
            let at = from + i + pat.len();
            let k: String = html[at..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if let Some(k) = valid(&k) { return Some(k); }
            from = at;
        }
    }
    None
}

/// Whether the page is for a signed-in member, a signed-out visitor, or Cloudflare's browser check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind { SignedIn, SignedOut, Blocked, Unknown }
pub fn page_kind(status: u16, final_url: &str, html: &str) -> PageKind {
    let low = html.to_ascii_lowercase();
    let cloudflare = low.contains("<title>just a moment") || low.contains("cf-browser-verification") || low.contains("challenges.cloudflare.com") || low.contains("cf-challenge") || low.contains("/cdn-cgi/challenge-platform");
    if cloudflare && (matches!(status, 403 | 429 | 503) || !low.contains("ips")) { return PageKind::Blocked; }
    let at_login = final_url.split('?').next().unwrap_or("").trim_end_matches('/').ends_with("/login") || final_url.contains("app=core&module=system&controller=login");
    if at_login || low.contains("id=\"elsignin_submit\"") { return PageKind::SignedOut; }
    let member = member_id(html);
    if low.contains("id=\"eluserlink\"") || member.map(|m| m > 0).unwrap_or(false) { return PageKind::SignedIn; }
    if low.contains("id=\"elusersignin\"") || member == Some(0) || low.contains("you must sign in") || low.contains("sign in to download") { return PageKind::SignedOut; }
    PageKind::Unknown
}
/// The member id Invision writes in its settings (`memberID: 123`); 0 for a visitor.
pub fn member_id(html: &str) -> Option<u64> {
    for pat in ["memberID: ", "memberID:", "'memberID', ", "\"memberID\":"] {
        if let Some(i) = html.find(pat) {
            let n: String = html[i + pat.len()..].trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = n.parse() { return Some(v); }
        }
    }
    None
}
/// The signed-in member's name (the user menu at the top).
pub fn display_name(html: &str) -> Option<String> {
    let i = html.find("id=\"elUserLink\"")?;
    let rest = &html[i..];
    let open = rest.find('>')?;
    let end = rest[open + 1..].find("</a>").map(|e| open + 1 + e).unwrap_or(rest.len());
    let name = text_of(&rest[open + 1..end]);
    let name = name.trim().to_string();
    if name.is_empty() || name.len() > 80 { None } else { Some(name) }
}
/// The page's title without the site's name.
pub fn title_of(html: &str) -> String {
    let Some(i) = html.find("<title>") else { return String::new() };
    let rest = &html[i + 7..];
    let t = text_of(&rest[..rest.find("</title>").unwrap_or(rest.len())]);
    t.trim_end_matches(" - LoversLab").trim_end_matches(" - Downloads").trim().to_string()
}

/// A LoversLab file page from an address: (the file's number, the page's address).
pub fn file_page(url: &str) -> Option<(u64, String)> {
    let u = url.trim();
    let rest = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")).unwrap_or(u);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if !matches!(host.to_ascii_lowercase().as_str(), "loverslab.com" | "www.loverslab.com") { return None; }
    let path = path.split(['?', '#']).next().unwrap_or("");
    let slug = path.strip_prefix("files/file/")?.split('/').next().unwrap_or("");
    let id: u64 = slug.split('-').next()?.parse().ok()?;
    if id == 0 { return None; }
    if !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '%' || c == '.') { return None; }
    Some((id, format!("{SITE}/files/file/{slug}/")))
}

/// One file on a download page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileChoice {
    /// Invision's record number (the link's r=); 0 for a page with a single download button.
    pub id: u64,
    pub name: String,
    /// As the page says it ("12.3 MB").
    pub size: String,
    pub link: String,
}
impl FileChoice {
    pub fn public(&self) -> Value { json!({"id": self.id, "name": self.name, "size": self.size}) }
}

fn query_param(link: &str, k: &str) -> Option<String> {
    link.split(['?', '&']).find_map(|kv| kv.strip_prefix(&format!("{k}=")).map(|v| v.split('#').next().unwrap_or("").to_string()))
}
/// Every href in the page, unescaped, with where it starts and ends in the page.
fn hrefs(html: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = html[from..].find("href=") {
        let at = from + i + 5;
        let q = html[at..].chars().next().unwrap_or(' ');
        if q == '"' || q == '\'' {
            if let Some(e) = html[at + 1..].find(q) { out.push((from + i, at + 1 + e, unescape(&html[at + 1..at + 1 + e]))); from = at + 1 + e; continue; }
        }
        from = at;
    }
    out
}
fn absolute(link: &str) -> String {
    if link.starts_with("https://") || link.starts_with("http://") { link.to_string() }
    else if let Some(r) = link.strip_prefix("//") { format!("https://{r}") }
    else if link.starts_with('/') { format!("{SITE}{link}") }
    else { link.to_string() }
}
fn is_download_link(link: &str) -> bool {
    let l = absolute(link);
    file_page(&l).is_some() && query_param(&l, "do").as_deref() == Some("download")
}
/// A size as a page writes it ("1.2 MB", "850 kB").
fn size_in(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    for w in words.windows(2) {
        let n = w[0].replace(',', "");
        let unit = w[1].trim_end_matches(['·', ',', ')']).to_ascii_lowercase();
        if n.parse::<f64>().is_ok() && matches!(unit.as_str(), "b" | "bytes" | "kb" | "mb" | "gb" | "kib" | "mib" | "gib") { return format!("{} {}", w[0], w[1].trim_end_matches(['·', ',', ')'])); }
    }
    String::new()
}
/// The text between two places, without the page's furniture.
fn name_in(chunk: &str) -> String {
    // Invision's own title in a download list item, else the line that looks like a file name, else the first words.
    for pat in ["ipsDataItem_title", "i-font-weight_600", "ipsType_break"] {
        if let Some(i) = chunk.rfind(pat) {
            let rest = &chunk[i..];
            if let Some(o) = rest.find('>') {
                let end = rest[o..].find("</h").or_else(|| rest[o..].find("</span")).or_else(|| rest[o..].find("</div")).map(|e| o + e).unwrap_or(rest.len());
                let t = text_of(&rest[o + 1..end]);
                if !t.is_empty() { return t; }
            }
        }
    }
    let t = text_of(chunk);
    let exts = [".7z", ".zip", ".rar", ".esp", ".esm", ".esl", ".bsa", ".fomod", ".exe", ".tar", ".gz"];
    if let Some(w) = t.split(" · ").find(|w| exts.iter().any(|e| w.to_ascii_lowercase().contains(e))) { return w.trim().to_string(); }
    t.split(" · ").next().unwrap_or("").chars().take(120).collect::<String>().trim().to_string()
}

/// The files on a download page (`?do=download`): each download link with its record number, the name and size shown
/// before it. A page with one plain download button (no record) gives that one, named after the page.
pub fn download_choices(html: &str) -> Vec<FileChoice> {
    let links = hrefs(html);
    let mut out: Vec<FileChoice> = Vec::new();
    let mut last_end = 0usize;
    for (at, end, link) in links.iter() {
        if !is_download_link(link) { continue; }
        let Some(r) = query_param(link, "r").and_then(|r| r.parse::<u64>().ok()) else { continue };
        if out.iter().any(|f| f.id == r) { continue; }
        let chunk = &html[last_end.min(*at)..*at];
        let name = name_in(chunk);
        out.push(FileChoice { id: r, name: if name.is_empty() { format!("File {}", out.len() + 1) } else { name }, size: size_in(&text_of(chunk)), link: absolute(link) });
        last_end = *end;
    }
    if out.is_empty() {
        if let Some((_, _, link)) = links.iter().find(|(_, _, l)| is_download_link(l) && query_param(l, "csrfKey").is_some()) {
            out.push(FileChoice { id: 0, name: title_of(html), size: String::new(), link: absolute(link) });
        }
    }
    out
}

/// Sites LoversLab authors keep files on instead: Hearth says so and opens the link.
pub fn offsite(url: &str) -> Option<&'static str> {
    let host = url.split("://").nth(1).unwrap_or("").split(['/', '?', '#', ':']).next().unwrap_or("").to_ascii_lowercase();
    let host = host.trim_start_matches("www.");
    let is = |h: &str| host == h || host.ends_with(&format!(".{h}"));
    if is("mega.nz") || is("mega.co.nz") || is("mega.io") { Some("MEGA") }
    else if is("drive.google.com") || is("docs.google.com") || is("drive.usercontent.google.com") { Some("Google Drive") }
    else if is("mediafire.com") { Some("MediaFire") }
    else if is("dropbox.com") || is("dropboxusercontent.com") { Some("Dropbox") }
    else if is("1drv.ms") || is("onedrive.live.com") { Some("OneDrive") }
    else if is("pixeldrain.com") { Some("Pixeldrain") }
    else if is("gofile.io") { Some("Gofile") }
    else if is("patreon.com") { Some("Patreon") }
    else if is("subscribestar.adult") || is("subscribestar.com") { Some("SubscribeStar") }
    else { None }
}
/// Links on a page to files kept elsewhere: (site, address), at most 6.
pub fn offsite_links(html: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (_, _, l) in hrefs(html) {
        if !l.starts_with("https://") { continue; }
        if let Some(site) = offsite(&l) { if !out.iter().any(|x| x.1 == l) { out.push((site.to_string(), l)); } }
        if out.len() >= 6 { break; }
    }
    out
}

/// Which file to fetch: the one with the wanted name (a modlist's), else the only one; else ask.
pub fn choose(files: &[FileChoice], want: &str) -> Option<usize> {
    let w = want.trim().to_lowercase();
    if !w.is_empty() {
        if let Some(i) = files.iter().position(|f| f.name.trim().to_lowercase() == w) { return Some(i); }
        let squash = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect::<String>();
        let ws = squash(&w);
        let close: Vec<usize> = files.iter().enumerate().filter(|(_, f)| squash(&f.name) == ws).map(|(i, _)| i).collect();
        if close.len() == 1 { return Some(close[0]); }
        return None;
    }
    if files.len() == 1 { Some(0) } else { None }
}

/// A downloaded "file" that's really a page (a sign-in page instead of the archive).
pub fn looks_like_html(head: &[u8]) -> bool {
    let s = String::from_utf8_lossy(&head[..head.len().min(512)]).trim_start().to_ascii_lowercase();
    s.starts_with("<!doctype html") || s.starts_with("<html") || s.starts_with("<head") || (s.starts_with('<') && s.contains("<body"))
}

/// A file name from a file's address (its last part, unescaped).
pub fn name_from_url(url: &str) -> String {
    let p = url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    util::safe_name(&crate::nexus::urldecode(p))
}

// ------------------------------------------------------------------ asking LoversLab (curl)

#[derive(Debug, Default)]
pub struct Resp { pub status: u16, pub location: String, pub content_type: String, pub final_url: String, pub body: String, pub set_cookies: Vec<(String, String)>, pub too_big: bool }

const MARK: &str = "\n--hearth-curl-done--\n";

/// One request, redirects not followed (each is looked at). Headers come back on curl's output, the body in a private
/// file read only when it's a page.
fn request(url: &str, cookies: &[(String, String)], form: Option<&str>) -> Result<Resp, String> {
    let q = crate::nexus::curl_quote;
    let dir = private_tmp()?;
    let body_file = dir.join("body");
    let mut cfg = format!("url = {}\noutput = {}\n", q(url), q(&body_file.to_string_lossy()));
    if !cookies.is_empty() && host_is_loverslab(url) { cfg.push_str(&format!("header = {}\n", q(&format!("Cookie: {}", cookie_header(cookies))))); }
    if let Some(f) = form { cfg.push_str(&format!("data-binary = {}\nheader = {}\n", q(f), q("Content-Type: application/x-www-form-urlencoded"))); }
    let mut child = std::process::Command::new("curl")
        .args(["-sS", "--proto", "=https", "-m", "30", "--connect-timeout", "15", "--max-filesize", &PAGE_MAX.to_string(), "-A", concat!("Hearth/", env!("CARGO_PKG_VERSION")),
               "-H", "Accept: text/html,application/xhtml+xml,*/*;q=0.8", "-D", "-", "-w", "\n--hearth-curl-done--\n%{http_code}\n%{redirect_url}\n%{url_effective}\n%{content_type}\n", "-K", "-"])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .spawn().map_err(|e| { let _ = std::fs::remove_dir_all(&dir); format!("No connection (curl: {e})") })?;
    if let Some(mut i) = child.stdin.take() { let _ = i.write_all(cfg.as_bytes()); }
    let out = child.wait_with_output().map_err(|e| format!("No connection ({e})"));
    let r = out.map(|o| {
        let mut r = parse_curl_output(&String::from_utf8_lossy(&o.stdout));
        r.too_big = o.status.code() == Some(63);
        let is_page = r.content_type.is_empty() || r.content_type.contains("html") || r.content_type.contains("json") || r.content_type.contains("text/plain");
        if is_page && !r.too_big {
            let mut b = Vec::new();
            if let Ok(mut f) = std::fs::File::open(&body_file) { let _ = Read::take(&mut f, PAGE_MAX).read_to_end(&mut b); }
            r.body = String::from_utf8_lossy(&b).to_string();
        }
        r
    });
    let _ = std::fs::remove_dir_all(&dir);
    let r = r?;
    if r.status == 0 && !r.too_big { return Err("No connection to LoversLab. Is this PC online?".into()); }
    Ok(r)
}

fn private_tmp() -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join(format!("hearth-ll-{}-{}", std::process::id(), util::now_ms() % 1_000_000_000));
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)] { use std::os::unix::fs::DirBuilderExt; b.mode(0o700); }
    b.recursive(true).create(&d).map_err(|e| format!("Couldn't make a private folder ({e})"))?;
    Ok(d)
}

pub fn host_is_loverslab(url: &str) -> bool {
    let host = url.split("://").nth(1).unwrap_or("").split(['/', '?', '#', ':']).next().unwrap_or("").to_ascii_lowercase();
    host == "loverslab.com" || host.ends_with(".loverslab.com")
}

/// curl's output: every header block (`-D -`), then our marker and the write-out lines.
pub fn parse_curl_output(out: &str) -> Resp {
    let (heads, tail) = out.rsplit_once(MARK).unwrap_or((out, ""));
    let mut t = tail.lines();
    let mut r = Resp { status: t.next().unwrap_or("0").trim().parse().unwrap_or(0), location: t.next().unwrap_or("").trim().to_string(), final_url: t.next().unwrap_or("").trim().to_string(),
                       content_type: t.next().unwrap_or("").trim().to_ascii_lowercase(), ..Default::default() };
    for line in heads.lines() {
        let l = line.trim_end_matches('\r');
        if let Some((k, v)) = l.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            if k == "set-cookie" { if let Some(c) = set_cookie_pair(v) { r.set_cookies.push(c); } }
            else if k == "location" && r.location.is_empty() { r.location = absolute(v.trim()); }
        }
    }
    r
}

// ------------------------------------------------------------------ signing in

/// Signs in with your LoversLab name (or email) and password: LoversLab's own sign-in form, once. Only LoversLab's
/// answer (its sign-in cookies) is kept; the password is never written anywhere.
pub fn sign_in(name: &str, password: &str) -> Result<Value, String> {
    let name = name.trim();
    if name.is_empty() { return Err("Type your LoversLab name or email.".into()); }
    if password.is_empty() { return Err("Type your LoversLab password.".into()); }
    let page = request(LOGIN_PAGE, &[], None)?;
    match page_kind(page.status, &page.final_url, &page.body) {
        PageKind::Blocked => return Err(BLOCKED.into()),
        _ => {}
    }
    if needs_browser_to_sign_in(&page.body) { return Err("LoversLab asks for a picture check to sign in, which only a browser can show. Use \"Use Hearth Browser's sign-in\" instead.".into()); }
    let key = csrf_key(&page.body).ok_or("LoversLab's sign-in page looked different from what Hearth knows. Use \"Use Hearth Browser's sign-in\" instead.")?;
    let first = usable_cookies(page.set_cookies.clone());
    let enc = crate::accounts::urlencode;
    let form = format!("csrfKey={}&auth={}&password={}&remember_me=1&_processLogin=usernamepassword", enc(&key), enc(name), enc(password));
    let r = request(LOGIN_PAGE, &first, Some(&form))?;
    let all = usable_cookies(first.into_iter().chain(r.set_cookies.clone()));
    if !has_sign_in(&all) {
        let low = r.body.to_ascii_lowercase();
        if low.contains("mfa") || low.contains("two-step") || low.contains("two step") || low.contains("verification code") { return Err("Your LoversLab account uses two-step sign-in. Use \"Use Hearth Browser's sign-in\": sign in on loverslab.com in Hearth Browser, and Hearth takes that sign-in.".into()); }
        if needs_browser_to_sign_in(&r.body) { return Err("LoversLab asks for a picture check to sign in, which only a browser can show. Use \"Use Hearth Browser's sign-in\" instead.".into()); }
        if page_kind(r.status, &r.final_url, &r.body) == PageKind::Blocked { return Err(BLOCKED.into()); }
        return Err("LoversLab didn't accept that name and password.".into());
    }
    finish_sign_in(all, "here")
}
fn needs_browser_to_sign_in(html: &str) -> bool {
    let low = html.to_ascii_lowercase();
    low.contains("g-recaptcha") || low.contains("h-captcha") || low.contains("cf-turnstile")
}
const BLOCKED: &str = "LoversLab is checking that visitors are people right now (Cloudflare), which only a browser can pass. Open the page in Hearth Browser, or try again in a while.";

/// Checks the cookies with LoversLab (its front page), learns the member's name, and keeps them.
fn finish_sign_in(cookies: Vec<(String, String)>, how: &str) -> Result<Value, String> {
    let member = member_of(&cookies);
    let mut s = Session { cookies, name: String::new(), member, how: how.into(), since: util::now_ms(), expired: false };
    if let Ok(r) = request(&format!("{SITE}/"), &s.cookies, None) {
        match page_kind(r.status, &r.final_url, &r.body) {
            PageKind::SignedOut => return Err("LoversLab says that sign-in has ended. Sign in again.".into()),
            _ => { if let Some(n) = display_name(&r.body) { s.name = n; } }
        }
        let fresh = usable_cookies(s.cookies.clone().into_iter().chain(r.set_cookies));
        if has_sign_in(&fresh) { s.cookies = fresh; }
    }
    keep(&s)?;
    *WAIT.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
    *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = (util::now_ms(), "ok".into());
    Ok(status())
}

/// Firefox profiles whose cookies can hold a LoversLab sign-in: Hearth Browser's first, then Firefox's (newest first).
pub fn browser_profiles() -> Vec<PathBuf> {
    let mut out = vec![util::data_dir().join("hearth-browser")];
    let mut others: Vec<(u64, PathBuf)> = Vec::new();
    for root in [util::home().join(".mozilla/firefox"), util::xdg_config().join("mozilla/firefox"), util::home().join(".var/app/org.mozilla.firefox/.mozilla/firefox")] {
        if let Ok(rd) = std::fs::read_dir(&root) {
            for e in rd.flatten() {
                let c = e.path().join("cookies.sqlite");
                if let Ok(m) = std::fs::metadata(&c) { others.push((util::mtime_ms(&m), e.path())); }
            }
        }
    }
    others.sort_by(|a, b| b.0.cmp(&a.0));
    out.extend(others.into_iter().map(|x| x.1));
    out
}

/// LoversLab's cookies from a Firefox profile's cookie file. The file (and its write-ahead log) is copied into a
/// private folder first, so the browser can keep running; the copy is removed straight after.
pub fn cookies_from_profile(profile: &Path) -> Vec<(String, String)> {
    let db = profile.join("cookies.sqlite");
    if !db.is_file() { return Vec::new(); }
    let Ok(dir) = private_tmp() else { return Vec::new() };
    let copy = dir.join("cookies.sqlite");
    let mut out = Vec::new();
    if std::fs::copy(&db, &copy).is_ok() {
        let _ = std::fs::copy(profile.join("cookies.sqlite-wal"), dir.join("cookies.sqlite-wal"));
        out = read_cookie_db(&copy);
    }
    let _ = std::fs::remove_dir_all(&dir);
    usable_cookies(out)
}
pub fn read_cookie_db(db: &Path) -> Vec<(String, String)> {
    let Ok(c) = rusqlite::Connection::open(db) else { return Vec::new() };
    let Ok(mut st) = c.prepare("SELECT name, value FROM moz_cookies WHERE (host = 'loverslab.com' OR host LIKE '%.loverslab.com') AND name LIKE 'ips4\\_%' ESCAPE '\\' ORDER BY lastAccessed") else { return Vec::new() };
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
    match rows { Ok(r) => r.flatten().collect(), Err(_) => Vec::new() }
}

/// What's going on with taking the browser's sign-in: "" (nothing), "waiting" or a problem to show.
static WAIT: Mutex<String> = Mutex::new(String::new());

/// "Use Hearth Browser's sign-in": takes it now when Hearth Browser is signed in to LoversLab; otherwise opens
/// LoversLab's sign-in page there and watches (5 minutes) for the sign-in to appear.
pub fn from_browser() -> Result<Value, String> {
    if let Some(c) = browser_sign_in() { return finish_sign_in(c, "browser"); }
    crate::guided::open_in_browser(LOGIN_PAGE)?;
    {
        let mut w = WAIT.lock().unwrap_or_else(|e| e.into_inner());
        let already = w.as_str() == "waiting";
        *w = "waiting".into();
        drop(w);
        if already { return Ok(status()); }
    }
    std::thread::spawn(|| {
        let until = util::now_ms() + 5 * 60_000;
        while util::now_ms() < until {
            std::thread::sleep(std::time::Duration::from_secs(3));
            if WAIT.lock().unwrap_or_else(|e| e.into_inner()).as_str() != "waiting" { return; }
            if let Some(c) = browser_sign_in() {
                let r = finish_sign_in(c, "browser");
                *WAIT.lock().unwrap_or_else(|e| e.into_inner()) = match r { Ok(_) => String::new(), Err(e) => e };
                return;
            }
        }
        *WAIT.lock().unwrap_or_else(|e| e.into_inner()) = "Hearth didn't see a LoversLab sign-in in Hearth Browser. Sign in there with \"Remember me\" ticked, then press \"Use Hearth Browser's sign-in\" again.".into();
    });
    Ok(status())
}
/// Stops watching the browser (Sign out, or the person gave up).
pub fn stop_waiting() { *WAIT.lock().unwrap_or_else(|e| e.into_inner()) = String::new(); }
fn browser_sign_in() -> Option<Vec<(String, String)>> {
    browser_profiles().iter().map(|p| cookies_from_profile(p)).find(|c| has_sign_in(c))
}

/// For the page: never a cookie.
pub fn status() -> Value {
    let s = session();
    let wait = WAIT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (at, c) = CHECKED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // "checked": "ok" or "out" as LoversLab said at checkedAt; "unsure" (with why) when it couldn't be asked; "" not
    // asked yet since Hearth started (the page asks, and says "Checking with LoversLab" meanwhile)
    let (checked, unsure) = match c.strip_prefix("unsure: ") { Some(why) => ("unsure".to_string(), why.to_string()), None => (c.clone(), String::new()) };
    json!({"signedIn": s.as_ref().map(|s| !s.expired).unwrap_or(false), "expired": s.as_ref().map(|s| s.expired).unwrap_or(false),
           "checked": if s.is_some() { checked } else { String::new() }, "checkedAt": at, "unsure": unsure,
           "name": s.as_ref().map(|s| s.name.clone()).unwrap_or_default(), "member": s.as_ref().map(|s| s.member).unwrap_or(0),
           "how": s.as_ref().map(|s| s.how.clone()).unwrap_or_default(), "since": s.as_ref().map(|s| s.since),
           "waiting": wait == "waiting", "problem": if wait == "waiting" { String::new() } else { wait }})
}

// ------------------------------------------------------------------ a file page, a file

/// What a file page offers, for the page: its files (or the files kept elsewhere), or why not.
pub fn look(url: &str) -> Result<Value, String> {
    let (id, page) = file_page(url).ok_or("That isn't a LoversLab file page. Its address looks like loverslab.com/files/file/12345-name/.")?;
    let base = json!({"page": page, "fileId": id});
    let Some(s) = session().filter(|s| !s.expired) else { return Ok(merge(base, json!({"signedOut": true}))) };
    match files_of(&page, &s)? {
        Look::SignedOut => { mark_expired(); Ok(merge(base, json!({"signedOut": true}))) }
        Look::Blocked => Ok(merge(base, json!({"blocked": true, "error": BLOCKED}))),
        Look::Files { title, files, offsite } => Ok(merge(base, json!({"title": title, "files": files.iter().map(FileChoice::public).collect::<Vec<_>>(),
            "offsite": offsite.iter().map(|(s, u)| json!({"site": s, "url": u})).collect::<Vec<_>>()}))),
    }
}
fn merge(mut a: Value, b: Value) -> Value { if let (Some(x), Some(y)) = (a.as_object_mut(), b.as_object()) { for (k, v) in y { x.insert(k.clone(), v.clone()); } } a }

pub enum Look { SignedOut, Blocked, Files { title: String, files: Vec<FileChoice>, offsite: Vec<(String, String)> } }

/// The download list of a file page (following LoversLab's own redirects to the page's full address, never into a file).
pub fn files_of(page: &str, s: &Session) -> Result<Look, String> {
    let mut url = format!("{page}?do=download");
    for _ in 0..4 {
        let r = request(&url, &s.cookies, None)?;
        match page_kind(r.status, if r.location.is_empty() { &r.final_url } else { &r.location }, &r.body) {
            PageKind::SignedOut => return Ok(Look::SignedOut),
            PageKind::Blocked => return Ok(Look::Blocked),
            _ => {}
        }
        if (300..400).contains(&r.status) && !r.location.is_empty() {
            if let Some(site) = offsite(&r.location) { return Ok(Look::Files { title: String::new(), files: Vec::new(), offsite: vec![(site.to_string(), r.location)] }); }
            if file_page(&r.location).is_some() { url = r.location; continue; }
            // straight to the file: a page with one file
            return Ok(Look::Files { title: String::new(), files: vec![FileChoice { id: 0, name: name_from_url(&r.location), size: String::new(), link: url }], offsite: Vec::new() });
        }
        if r.status == 404 { return Err("LoversLab has no file at that address anymore (it was taken down or moved).".into()); }
        if r.status == 403 { return Err("LoversLab says your account can't download that file (403). Open the page to see why.".into()); }
        if !(200..300).contains(&r.status) { return Err(format!("LoversLab had a problem with that page ({}). Try again in a while.", r.status)); }
        if r.too_big || !r.body.contains('<') {
            return Ok(Look::Files { title: String::new(), files: vec![FileChoice { id: 0, name: name_from_url(&url), size: String::new(), link: url }], offsite: Vec::new() });
        }
        let files = download_choices(&r.body);
        let mut off = Vec::new();
        if files.is_empty() {
            off = offsite_links(&r.body);
            if off.is_empty() {
                // the description on the file page itself names where the files are
                if let Ok(p) = request(page, &s.cookies, None) { off = offsite_links(&p.body); }
            }
        }
        return Ok(Look::Files { title: title_of(&r.body), files, offsite: off });
    }
    Err("LoversLab kept sending that page somewhere else. Open it in the browser.".into())
}

/// Where a chosen file's bytes are.
#[derive(Debug, Clone, PartialEq)]
pub enum Resolved { Here { url: String, name: String }, OffSite { site: String, url: String }, SignedOut, Blocked }

/// A file's link (with its csrfKey) asked once without following: LoversLab answers with the file's own address.
pub fn resolve_link(link: &str, s: &Session) -> Result<Resolved, String> {
    let mut url = link.to_string();
    for _ in 0..4 {
        let r = request(&url, &s.cookies, None)?;
        if (300..400).contains(&r.status) && !r.location.is_empty() {
            let loc = r.location.clone();
            if page_kind(r.status, &loc, "") == PageKind::SignedOut { return Ok(Resolved::SignedOut); }
            if let Some(site) = offsite(&loc) { return Ok(Resolved::OffSite { site: site.into(), url: loc }); }
            if !loc.starts_with("https://") { return Err("LoversLab sent the file to an address that isn't secure (not https). Open the page in the browser.".into()); }
            if host_is_loverslab(&loc) && file_page(&loc).is_some() { url = loc; continue; }
            return Ok(Resolved::Here { name: name_from_url(&loc), url: loc });
        }
        if (200..300).contains(&r.status) && (r.too_big || !r.content_type.contains("html")) { return Ok(Resolved::Here { name: name_from_url(&url), url }); }
        match page_kind(r.status, &r.final_url, &r.body) {
            PageKind::SignedOut => return Ok(Resolved::SignedOut),
            PageKind::Blocked => return Ok(Resolved::Blocked),
            _ => {}
        }
        // A page in between (the file's terms to agree to): its one download link, once.
        if let Some(next) = download_choices(&r.body).into_iter().map(|f| f.link).find(|l| l != &url) { url = next; continue; }
        return Err(format!("LoversLab showed a page instead of the file ({}). Open the page in the browser.", r.status));
    }
    Err("LoversLab kept sending that file somewhere else. Open the page in the browser.".into())
}

/// For the download queue: the address of file `record` (or the one named `want`) on `page`. Errors are said in plain
/// words; "signed-out" marks the sign-in as run out.
pub fn file_url(page: &str, record: u64, want: &str) -> Result<(String, String), String> {
    let s = session().filter(|s| !s.expired).ok_or(SIGN_IN)?;
    let files = match files_of(page, &s)? {
        Look::SignedOut => { mark_expired(); return Err(SIGN_IN.into()); }
        Look::Blocked => return Err(BLOCKED.into()),
        Look::Files { files, offsite, .. } => {
            if files.is_empty() {
                return Err(match offsite.first() { Some((site, _)) => format!("This mod's files are on {site}, not on LoversLab: open the link on its page."), None => "That page has no files to download.".into() });
            }
            files
        }
    };
    let by_record = if record > 0 { files.iter().position(|f| f.id == record) } else { None };
    let pick = by_record.or_else(|| choose(&files, want))
        .ok_or_else(|| if want.is_empty() { "That page has several files: choose one.".to_string() } else { format!("LoversLab's page has no file named {want} now (the author may have put up a newer version). Fetch it in the browser.") })?;
    let f = &files[pick];
    match resolve_link(&f.link, &s)? {
        Resolved::Here { url, name } => Ok((url, if f.name.is_empty() || f.id == 0 { name } else { f.name.clone() })),
        Resolved::OffSite { site, .. } => Err(format!("This file is kept on {site}, not on LoversLab: open its link on the page.")),
        Resolved::SignedOut => { mark_expired(); Err(SIGN_IN.into()) }
        Resolved::Blocked => Err(BLOCKED.into()),
    }
}
pub const SIGN_IN: &str = "Your LoversLab sign-in has run out. Sign in to LoversLab again (Accounts), then press Try again.";

/// The Cookie header for a file's address on LoversLab itself (none for any other site).
pub fn cookie_for(url: &str) -> Option<String> {
    if !host_is_loverslab(url) { return None; }
    session().map(|s| cookie_header(&s.cookies)).filter(|c| !c.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Recorded the way Invision Community 4 writes them (LoversLab's download pages), with made-up names and keys.
    const SIGNED_IN_MULTI: &str = r#"<!DOCTYPE html>
<html lang="en-US" dir="ltr">
<head><title>Download Some Body Mod SE - Downloads - LoversLab</title>
<script type="text/javascript">var ipsDebug = false; var ipsSettings = { cookie_path: "/", cookie_prefix: "ips4_", csrfKey: "3f2a9c1d7e6b5a40f1e2d3c4b5a69788", memberID: 4242, lazyLoadEnabled: true };</script>
</head><body class="ipsApp ipsApp_front">
<ul id="elUserNav"><li><a href="https://www.loverslab.com/profile/4242-tester/" id="elUserLink" data-ipsMenu>Tester&nbsp;<i class="fa fa-caret-down"></i></a></li></ul>
<div class="ipsBox">
<h2 class="ipsType_sectionTitle ipsType_reset">Download files</h2>
<ul class="ipsDataList ipsDataList_reducedSpacing">
  <li class="ipsDataItem">
    <div class="ipsDataItem_main">
      <h4 class="ipsDataItem_title ipsContained_container"><span class="ipsType_break ipsContained">SomeBody SE 2.1.7z</span></h4>
      <p class="ipsDataItem_meta ipsType_reset ipsType_light ipsType_blendLinks">12.3 MB &middot; 4,567 downloads</p>
    </div>
    <div class="ipsDataItem_generic ipsDataItem_size4 ipsType_right">
      <a href="https://www.loverslab.com/files/file/12345-some-body-mod-se/?do=download&amp;r=987654&amp;confirm=1&amp;t=1&amp;csrfKey=3f2a9c1d7e6b5a40f1e2d3c4b5a69788" class="ipsButton ipsButton_primary ipsButton_small" data-action="download">Download</a>
    </div>
  </li>
  <li class="ipsDataItem">
    <div class="ipsDataItem_main">
      <h4 class="ipsDataItem_title ipsContained_container"><span class="ipsType_break ipsContained">SomeBody SE 2.1 - Optional Textures.zip</span></h4>
      <p class="ipsDataItem_meta ipsType_reset ipsType_light ipsType_blendLinks">850 kB &middot; 1,203 downloads</p>
    </div>
    <div class="ipsDataItem_generic ipsDataItem_size4 ipsType_right">
      <a href="https://www.loverslab.com/files/file/12345-some-body-mod-se/?do=download&amp;r=987655&amp;confirm=1&amp;t=1&amp;csrfKey=3f2a9c1d7e6b5a40f1e2d3c4b5a69788" class="ipsButton ipsButton_primary ipsButton_small" data-action="download">Download</a>
    </div>
  </li>
</ul></div></body></html>"#;

    const SIGNED_IN_ONE: &str = r#"<html><head><title>Little Tweak - LoversLab</title>
<script>ips.setSetting( 'csrfKey', "aa11bb22cc33dd44ee55ff6677889900" ); var ipsSettings = { memberID: 77 };</script></head>
<body><a href="/profile/77-me/" id="elUserLink">me</a>
<ul class="ipsDataList"><li class="ipsDataItem"><h4 class="ipsDataItem_title"><span class="ipsType_break">LittleTweak.esp</span></h4><p class="ipsDataItem_meta">20 kB</p>
<a href="/files/file/555-little-tweak/?do=download&amp;r=1001&amp;confirm=1&amp;t=1&amp;csrfKey=aa11bb22cc33dd44ee55ff6677889900">Download</a></li></ul></body></html>"#;

    const SIGNED_OUT: &str = r#"<!DOCTYPE html><html><head><title>Sign In - LoversLab</title>
<script>var ipsSettings = { csrfKey: "0011223344556677889900aabbccddee", memberID: 0 };</script></head>
<body><ul id="elUserNav"><li><a href="https://www.loverslab.com/login/" data-ipsMenu id="elUserSignIn">Existing user? Sign In</a></li></ul>
<form accept-charset="utf-8" method="post" action="https://www.loverslab.com/login/"><input type="hidden" name="csrfKey" value="0011223344556677889900aabbccddee">
<input type="email" name="auth"><input type="password" name="password"><button type="submit" name="_processLogin" value="usernamepassword" id="elSignIn_submit">Sign In</button></form></body></html>"#;

    const OFFSITE_ONLY: &str = r#"<html><head><title>Big Voice Pack - LoversLab</title><script>var ipsSettings = { csrfKey: "ffeeddccbbaa99887766554433221100", memberID: 4242 };</script></head>
<body><a id="elUserLink" href="/profile/4242-tester/">Tester</a>
<section class="ipsType_normal"><div data-role="commentContent"><p>The pack is too big for LoversLab, so it's here:</p>
<p><a href="https://mega.nz/file/AbCdEfGh#1234567890abcdefghijklmnopqrstuvwxyzABCD" rel="external nofollow">MEGA</a> and <a href="https://drive.google.com/file/d/1A2b3C4d5E6f7G8h9I0j/view?usp=sharing" rel="external nofollow">Google Drive</a></p>
<p><a href="https://www.loverslab.com/topic/999-support/">Support topic</a></p></div></section></body></html>"#;

    const CLOUDFLARE: &str = r#"<!DOCTYPE html><html lang="en-US"><head><title>Just a moment...</title><meta http-equiv="refresh" content="390"></head>
<body><div id="challenge-stage"></div><script src="/cdn-cgi/challenge-platform/h/g/orchestrate/chl_page/v1?ray=abc"></script></body></html>"#;

    const LOGIN_MFA: &str = r#"<html><head><title>Two-Step Verification - LoversLab</title></head><body><form method="post"><input type="hidden" name="mfa_auth" value="1"><p>Enter the verification code from your authenticator app</p></form></body></html>"#;

    #[test]
    fn reads_a_download_list() {
        let f = download_choices(SIGNED_IN_MULTI);
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!(f[0].id, 987654);
        assert_eq!(f[0].name, "SomeBody SE 2.1.7z");
        assert_eq!(f[0].size, "12.3 MB");
        assert_eq!(f[1].name, "SomeBody SE 2.1 - Optional Textures.zip");
        assert_eq!(f[1].size, "850 kB");
        assert!(f[0].link.starts_with("https://www.loverslab.com/files/file/12345-some-body-mod-se/?do=download&r=987654&"), "{}", f[0].link);
        assert!(f[0].link.contains("csrfKey=3f2a9c1d7e6b5a40f1e2d3c4b5a69788"), "the link carries its csrfKey, unescaped");
        assert!(!f[0].link.contains("&amp;"));
        // a relative link becomes LoversLab's own address
        let one = download_choices(SIGNED_IN_ONE);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].id, one[0].name.as_str(), one[0].size.as_str()), (1001, "LittleTweak.esp", "20 kB"));
        assert!(one[0].link.starts_with("https://www.loverslab.com/files/file/555-little-tweak/?do=download&r=1001"));
        // a page with only a plain download button gives that one, named after the page
        let plain = r#"<title>Plain Mod - LoversLab</title><a href="https://www.loverslab.com/files/file/9-plain/?do=download&amp;csrfKey=aabbccddeeff0011">Download this file</a>"#;
        let p = download_choices(plain);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].id, p[0].name.as_str()), (0, "Plain Mod"));
        // links elsewhere are not files
        assert!(download_choices(OFFSITE_ONLY).is_empty());
    }

    #[test]
    fn finds_the_csrf_key_and_the_member() {
        assert_eq!(csrf_key(SIGNED_IN_MULTI).as_deref(), Some("3f2a9c1d7e6b5a40f1e2d3c4b5a69788"));
        assert_eq!(csrf_key(SIGNED_IN_ONE).as_deref(), Some("aa11bb22cc33dd44ee55ff6677889900"));
        assert_eq!(csrf_key(SIGNED_OUT).as_deref(), Some("0011223344556677889900aabbccddee"));
        assert_eq!(csrf_key(r#"<form><input type="hidden" name="csrfKey" value="abcdef0123456789"></form>"#).as_deref(), Some("abcdef0123456789"));
        assert_eq!(csrf_key(r#"<a href="/x/?do=y&amp;csrfKey=0123456789abcdef">"#).as_deref(), Some("0123456789abcdef"));
        assert_eq!(csrf_key("<p>no key here</p>"), None);
        assert_eq!(member_id(SIGNED_IN_MULTI), Some(4242));
        assert_eq!(member_id(SIGNED_OUT), Some(0));
        assert_eq!(display_name(SIGNED_IN_MULTI).as_deref(), Some("Tester"));
        assert_eq!(display_name(SIGNED_OUT), None);
        assert_eq!(title_of(SIGNED_IN_MULTI), "Download Some Body Mod SE");
    }

    #[test]
    fn knows_signed_out_and_cloudflare() {
        assert_eq!(page_kind(200, "https://www.loverslab.com/files/file/12345-x/?do=download", SIGNED_IN_MULTI), PageKind::SignedIn);
        assert_eq!(page_kind(200, "https://www.loverslab.com/files/file/12345-x/?do=download", SIGNED_OUT), PageKind::SignedOut);
        // LoversLab sending the download to its sign-in page
        assert_eq!(page_kind(302, "https://www.loverslab.com/login/?ref=aHR0cHM6", ""), PageKind::SignedOut);
        assert_eq!(page_kind(302, "https://www.loverslab.com/index.php?app=core&module=system&controller=login", ""), PageKind::SignedOut);
        assert_eq!(page_kind(403, "https://www.loverslab.com/files/file/1-x/", CLOUDFLARE), PageKind::Blocked);
        assert_eq!(page_kind(503, "https://www.loverslab.com/", CLOUDFLARE), PageKind::Blocked);
        assert_eq!(page_kind(302, "https://cdn.example.net/a.7z", ""), PageKind::Unknown);
        assert!(!needs_browser_to_sign_in(SIGNED_OUT));
        assert!(needs_browser_to_sign_in(r#"<div class="g-recaptcha" data-sitekey="x"></div>"#));
        assert!(LOGIN_MFA.to_ascii_lowercase().contains("mfa"));
    }

    #[test]
    fn files_kept_elsewhere_are_said() {
        let o = offsite_links(OFFSITE_ONLY);
        assert_eq!(o.len(), 2, "{o:?}");
        assert_eq!(o[0].0, "MEGA");
        assert!(o[0].1.starts_with("https://mega.nz/file/AbCdEfGh#"));
        assert_eq!(o[1].0, "Google Drive");
        assert_eq!(offsite("https://www.mediafire.com/file/abc/x.7z/file"), Some("MediaFire"));
        assert_eq!(offsite("https://mega.co.nz/#!abc"), Some("MEGA"));
        assert_eq!(offsite("https://www.loverslab.com/files/file/1-x/"), None);
        assert_eq!(offsite("https://notmega.nz.example.com/x"), None);
        assert_eq!(offsite("https://evilmega.nz/x"), None);
    }

    #[test]
    fn chooses_the_file() {
        let f = download_choices(SIGNED_IN_MULTI);
        assert_eq!(choose(&f, ""), None, "two files and no name: ask");
        assert_eq!(choose(&f, "SomeBody SE 2.1.7z"), Some(0));
        assert_eq!(choose(&f, "somebody se 2.1 - optional textures.zip"), Some(1), "a modlist's name, any case");
        assert_eq!(choose(&f, "SomeBody_SE_2.1.7z"), Some(0), "spaces written as underscores");
        assert_eq!(choose(&f, "SomeBody SE 2.0.7z"), None, "an older version isn't taken");
        let one = download_choices(SIGNED_IN_ONE);
        assert_eq!(choose(&one, ""), Some(0), "one file: that one");
        assert_eq!(choose(&[], ""), None);
    }

    #[test]
    fn file_pages_from_addresses() {
        assert_eq!(file_page("https://www.loverslab.com/files/file/12345-some-body-mod-se/"), Some((12345, "https://www.loverslab.com/files/file/12345-some-body-mod-se/".into())));
        assert_eq!(file_page("loverslab.com/files/file/12345-some-body-mod-se/?do=download&r=1").map(|x| x.0), Some(12345));
        assert_eq!(file_page("https://www.loverslab.com/files/file/77/").map(|x| x.1), Some("https://www.loverslab.com/files/file/77/".into()));
        assert_eq!(file_page("https://www.loverslab.com/topic/999-support/"), None);
        assert_eq!(file_page("https://www.nexusmods.com/skyrimspecialedition/mods/1"), None);
        assert_eq!(file_page("https://loverslab.com.evil.example/files/file/1-x/"), None);
        assert_eq!(file_page("https://www.loverslab.com/files/file/0-x/"), None);
        assert!(host_is_loverslab("https://www.loverslab.com/x") && host_is_loverslab("https://files.loverslab.com/a.7z"));
        assert!(!host_is_loverslab("https://loverslab.com.evil.example/") && !host_is_loverslab("https://mega.nz/x"));
        // the sign-in goes to LoversLab only: never with a file kept anywhere else
        for other in ["https://mega.nz/file/x", "https://cdn.example.net/a.7z", "https://loverslab.com.evil.example/a.7z"] {
            assert_eq!(cookie_for(other), None, "{other}");
        }
        assert_eq!(name_from_url("https://files.example.net/monthly_2026_12/SomeBody%20SE%202.1.7z?expires=1"), "SomeBody SE 2.1.7z");
    }

    #[test]
    fn keeps_only_loverslabs_sign_in() {
        let c = usable_cookies(vec![("ips4_member_id".into(), "4242".into()), ("ips4_login_key".into(), "a1b2c3".into()), ("cf_clearance".into(), "x".into()),
                                    ("ips4_device_key".into(), "d4".into()), ("ips4_bad".into(), "has;semicolon".into()), ("ips4_gone".into(), "deleted".into())]);
        assert_eq!(c.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["ips4_member_id", "ips4_login_key", "ips4_device_key"]);
        assert!(has_sign_in(&c));
        assert_eq!(cookie_header(&c), "ips4_member_id=4242; ips4_login_key=a1b2c3; ips4_device_key=d4");
        assert!(!has_sign_in(&usable_cookies(vec![("ips4_member_id".into(), "0".into()), ("ips4_login_key".into(), "k".into())])), "a visitor isn't signed in");
        assert!(!has_sign_in(&usable_cookies(vec![("ips4_member_id".into(), "5".into())])), "a member id alone isn't a sign-in");
        // a later value of the same cookie wins (the sign-in form's answer over the first page's)
        let d = usable_cookies(vec![("ips4_IPSSessionFront".into(), "old".into()), ("ips4_IPSSessionFront".into(), "new".into())]);
        assert_eq!(d, vec![("ips4_IPSSessionFront".to_string(), "new".to_string())]);
        assert_eq!(set_cookie_pair(" ips4_login_key=abc123; expires=Fri, 10-Dec-2027 10:00:00 GMT; path=/; secure; HttpOnly"), Some(("ips4_login_key".into(), "abc123".into())));
        assert_eq!(set_cookie_pair(" ips4_login_key=deleted; expires=Thu, 01-Jan-1970 00:00:01 GMT; Max-Age=0; path=/"), None);
        let s = Session { cookies: c.clone(), name: "Tester".into(), member: 4242, how: "here".into(), since: 5, expired: false };
        assert_eq!(session_from_json(&session_to_json(&s)), Some(s));
        assert_eq!(session_from_json(&json!({"cookies": {"cf_clearance": "x"}})), None);
    }

    #[test]
    fn the_session_file_is_yours_only() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("nimbus").join("loverslab-session.json");
        let s = Session { cookies: vec![("ips4_member_id".into(), "1".into()), ("ips4_login_key".into(), "k".into())], ..Default::default() };
        crate::accounts::write_secret(&f, &session_to_json(&s)).unwrap();
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600); }
        assert!(status()["cookies"].is_null(), "the page never gets a cookie");
    }

    #[test]
    fn the_sign_in_is_checked_live() {
        // red flag 18: LoversLab's own answer decides "signed in", never the saved file alone
        assert_eq!(verdict(Ok((200, "https://www.loverslab.com/", SIGNED_IN_MULTI))), "ok");
        assert_eq!(verdict(Ok((200, "https://www.loverslab.com/", SIGNED_OUT))), "out", "the cookies ran out: LoversLab shows a visitor's page");
        assert_eq!(verdict(Ok((302, "https://www.loverslab.com/login/?ref=x", ""))), "out", "sent to the sign-in page");
        assert!(verdict(Ok((503, "https://www.loverslab.com/", CLOUDFLARE))).starts_with("unsure: "), "Cloudflare's check: can't tell, and says so");
        assert!(verdict(Ok((500, "https://www.loverslab.com/", "<p>oops</p>"))).starts_with("unsure: "));
        assert!(verdict(Err("No connection to LoversLab. Is this PC online?")).contains("No connection"), "offline: can't tell, and says why");
        // nothing kept: nothing claimed
        let s = status();
        if session().is_none() { assert_eq!(s["checked"], "", "{s}"); assert_eq!(s["signedIn"], false); }
    }

    #[test]
    fn signing_out_deletes_the_sign_in() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("loverslab-session.json");
        let s = Session { cookies: vec![("ips4_member_id".into(), "1".into()), ("ips4_login_key".into(), "k".into())], ..Default::default() };
        crate::accounts::write_secret(&f, &session_to_json(&s)).unwrap();
        // a half-written copy left by a crash goes too; other files stay
        std::fs::write(t.path().join(".loverslab-session.json.123.tmp"), "{}").unwrap();
        std::fs::write(t.path().join("nexus.json"), "{}").unwrap();
        remove_session(&f);
        assert!(!f.exists());
        assert!(!t.path().join(".loverslab-session.json.123.tmp").exists());
        assert!(t.path().join("nexus.json").exists());
        remove_session(&f); // twice: nothing to do, no problem
    }

    #[test]
    fn reads_curls_answer() {
        let out = "HTTP/2 302 \r\nlocation: https://www.loverslab.com/login/\r\nset-cookie: ips4_IPSSessionFront=s1; path=/; secure\r\n\r\n\n--hearth-curl-done--\n302\nhttps://www.loverslab.com/login/\nhttps://www.loverslab.com/files/file/1-x/?do=download\ntext/html;charset=utf-8\n";
        let r = parse_curl_output(out);
        assert_eq!(r.status, 302);
        assert_eq!(r.location, "https://www.loverslab.com/login/");
        assert_eq!(r.set_cookies, vec![("ips4_IPSSessionFront".to_string(), "s1".to_string())]);
        assert_eq!(r.content_type, "text/html;charset=utf-8");
        assert_eq!(page_kind(r.status, &r.location, ""), PageKind::SignedOut);
        let file = "HTTP/2 302 \r\nLocation: https://cdn.example.net/files/monthly_2026_12/a.7z?k=1\r\n\r\n\n--hearth-curl-done--\n302\nhttps://cdn.example.net/files/monthly_2026_12/a.7z?k=1\nhttps://www.loverslab.com/files/file/1-x/?do=download&r=2\n\n";
        let r = parse_curl_output(file);
        assert_eq!(r.location, "https://cdn.example.net/files/monthly_2026_12/a.7z?k=1");
        assert_eq!(offsite(&r.location), None);
        assert_eq!(name_from_url(&r.location), "a.7z");
    }

    #[test]
    fn pages_are_not_files() {
        assert!(looks_like_html(SIGNED_OUT.as_bytes()));
        assert!(looks_like_html(b"  <html><body>Sign in</body></html>"));
        assert!(!looks_like_html(b"7z\xbc\xaf\x27\x1c\x00\x04"));
        assert!(!looks_like_html(b"PK\x03\x04"));
    }

    #[test]
    fn reads_a_browsers_cookie_file() {
        let t = tempfile::tempdir().unwrap();
        let db = t.path().join("cookies.sqlite");
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch("CREATE TABLE moz_cookies (id INTEGER PRIMARY KEY, originAttributes TEXT NOT NULL DEFAULT '', name TEXT, value TEXT, host TEXT, path TEXT, expiry INTEGER, lastAccessed INTEGER, creationTime INTEGER, isSecure INTEGER, isHttpOnly INTEGER);
            INSERT INTO moz_cookies (name, value, host, path, lastAccessed) VALUES ('ips4_member_id', '4242', '.loverslab.com', '/', 1);
            INSERT INTO moz_cookies (name, value, host, path, lastAccessed) VALUES ('ips4_login_key', 'lk', 'www.loverslab.com', '/', 2);
            INSERT INTO moz_cookies (name, value, host, path, lastAccessed) VALUES ('ips4_member_id', '9', '.notloverslab.com', '/', 3);
            INSERT INTO moz_cookies (name, value, host, path, lastAccessed) VALUES ('cf_clearance', 'x', '.loverslab.com', '/', 4);
            INSERT INTO moz_cookies (name, value, host, path, lastAccessed) VALUES ('ips4Xtrick', 'x', '.loverslab.com', '/', 5);
            INSERT INTO moz_cookies (name, value, host, path, lastAccessed) VALUES ('sid', 'other-site', '.example.com', '/', 6);").unwrap();
        drop(c);
        let got = cookies_from_profile(t.path());
        assert_eq!(got, vec![("ips4_member_id".to_string(), "4242".to_string()), ("ips4_login_key".to_string(), "lk".to_string())]);
        assert!(has_sign_in(&got));
        assert!(cookies_from_profile(&t.path().join("nothing-here")).is_empty());
    }
}
