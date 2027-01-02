//! The one cleaner: what may never be in the log is taken out before a line is written, whoever wrote it. Passwords, codes, keys, web
//! addresses, e-mail and message addresses, the names of your networks; your own files only by their folder and kind.
//! Hearth's own programs don't hand such things in; this is for what other programs say, and for mistakes.

use regex_lite::{Captures, Regex};
use std::sync::OnceLock;

type With = fn(&Captures) -> String;

struct Rule {
    re: Regex,
    /// One of these must be in the text (small letters), or the rule isn't looked at: most lines have none.
    hints: &'static [&'static str],
    with: With,
}

fn g<'a>(c: &'a Captures, n: usize) -> &'a str {
    c.get(n).map_or("", |m| m.as_str())
}

/// Folders everybody has: their names say nothing about anybody.
const FOLDERS: [&str; 10] = ["Documents", "Pictures", "Music", "Videos", "Downloads", "Desktop", "Public", "Templates", "Games", "Apps"];

/// "~/Documents/Tax 2025/letter to mom.odt couldn't be opened": what's a name goes, what comes after it stays.
fn own_file(rest: &str) -> (String, &str) {
    let b = rest.as_bytes();
    // The end of the name: an ending like ".odt" with a space or nothing after it. None: all of it might be the name.
    let mut end = None;
    for (i, _) in rest.match_indices('.') {
        let n = b[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
        if (1..=5).contains(&n) && b.get(i + 1 + n).is_none_or(|c| *c == b' ') {
            end = Some((i, i + 1 + n));
            break;
        }
    }
    match end {
        Some((dot, e)) => (format!("….{}", &rest[dot + 1..e]), &rest[e..]),
        None => ("…".into(), ""),
    }
}

fn home_file(c: &Captures) -> String {
    let (first, rest) = (g(c, 1), g(c, 2));
    let word = first.split(' ').next().unwrap_or("");
    let known = FOLDERS.contains(&first) || (rest.is_empty() && FOLDERS.contains(&word));
    match (known, rest.trim_start_matches('/')) {
        (true, "") => g(c, 0).to_string(),
        (true, r) => {
            let (name, after) = own_file(r);
            format!("~/{first}/{name}{after}")
        }
        (false, "") => {
            let (name, after) = own_file(first);
            format!("~/{name}{after}")
        }
        (false, r) => {
            let (name, after) = own_file(r);
            format!("~/…/{name}{after}")
        }
    }
}

/// Words after "password is" and its like that say how it went, not what it is.
const FINE: &[&str] = &[
    "wrong", "right", "not", "needed", "empty", "required", "incorrect", "asked", "missing", "set", "changed", "too", "the", "a", "an", "invalid", "ok", "correct", "none", "null", "true", "false", "yes", "no", "used", "for", "being",
    "expired", "removed", "saved", "[removed]",
];

fn secret(c: &Captures) -> String {
    let v = g(c, 3).trim_matches(['"', '\'']).trim_end_matches(['.', ',', ')']).to_ascii_lowercase();
    if FINE.contains(&v.as_str()) || v.starts_with('[') {
        return g(c, 0).into();
    }
    format!("{}{}[removed]", g(c, 1), g(c, 2))
}

fn code(c: &Captures) -> String {
    // "exit code 1234", "error code: 1067", "key code 57416" say what went wrong
    if ["exit", "error", "status", "return", "key", "scan", "http", "result", "signal", "country", "product", "source"].contains(&g(c, 1).trim().to_ascii_lowercase().as_str()) {
        return g(c, 0).into();
    }
    format!("{}{}{}[removed]", g(c, 1), g(c, 2), g(c, 3))
}

fn long_key(c: &Captures) -> String {
    let t = g(c, 0);
    let has = |f: fn(&char) -> bool| t.chars().any(|x| f(&x));
    if has(char::is_ascii_uppercase) && has(char::is_ascii_lowercase) && has(char::is_ascii_digit) { "[key]".into() } else { t.into() }
}

fn address(c: &Captures) -> String {
    let t = g(c, 0);
    let n: Vec<u32> = t.split('.').filter_map(|x| x.parse().ok()).collect();
    let home = n.len() != 4 || n.iter().any(|x| *x > 255) || matches!(n[0], 0 | 10 | 127 | 224..=255) || (n[0], n[1]) == (192, 168) || (n[0], n[1]) == (169, 254) || (n[0] == 172 && (16..32).contains(&n[1])) || (n[0] == 100 && (64..128).contains(&n[1]));
    if home { t.into() } else { "[internet address]".into() }
}

fn scheme(c: &Captures) -> String {
    // (Steam's say which game was asked for; every other one may carry a sign-in)
    let (s, rest) = (g(c, 1).to_ascii_lowercase(), g(c, 2));
    if s == "steam" && rest.starts_with("run") && rest.trim_start_matches(|x: char| x.is_ascii_alphabetic()).trim_matches('/').chars().all(|x| x.is_ascii_digit() || x == '/') {
        return g(c, 0).into();
    }
    if s.starts_with("http") { "[web address]".into() } else { format!("[{s} address]") }
}

fn rules() -> &'static [Rule] {
    static R: OnceLock<Vec<Rule>> = OnceLock::new();
    R.get_or_init(|| {
        let mut v = Vec::new();
        let mut add = |hints: &'static [&'static str], re: &str, with: With| v.push(Rule { re: Regex::new(re).expect("a rule of the cleaner"), hints, with });
        add(&["-----begin"], r"-----BEGIN .*", |_| "[key]".into());
        add(&["file://"], r"(?i)file://", |_| String::new());
        add(&["://"], r#"(?i)\b([a-z][a-z0-9+.-]{1,20})://([^\s"'<>|]*)"#, scheme);
        add(&["magnet:", "mailto:", "tel:"], r#"(?i)\b(magnet|mailto|tel):[^\s"'<>|]+"#, |c| format!("[{} address]", g(c, 1).to_ascii_lowercase()));
        add(&["www."], r#"(?i)\bwww\.[^\s"'<>|]+"#, |_| "[web address]".into());
        add(&["@"], r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}", |_| "[email]".into());
        add(&[".com", ".org", ".net", ".edu", ".gov", ".tv", ".info", ".gg", ".xxx"], r#"(?i)\b(?:[a-z0-9-]+\.)+(?:com|org|net|edu|gov|tv|info|gg|xxx)\b(?:/[^\s"'<>|]*)?"#, |c| {
            // ("org.freedesktop.login1" is a name on the message bus: nothing of this kind stands before its ".org")
            if g(c, 0).to_ascii_lowercase().ends_with("x.org") { g(c, 0).into() } else { "[web address]".into() }
        });
        add(&["bearer", "basic"], r"(?i)\b(bearer\s+[A-Za-z0-9._~+/=-]{8,}|basic\s+[A-Za-z0-9+/]{8,}={1,2})", |_| "[removed]".into());
        add(
            &["password", "passwd", "passphrase", "passcode", "passwort", "psk", "secret", "token", "key", "cookie", "authorization", "credential", "session", "otp", "pin"],
            r#"(?i)\b([a-z0-9_-]*(?:password|passwd|passphrase|passcode|passwort|psk|secret|token|api[_-]?key|access[_-]?key|private[_-]?key|encryption[_-]?key|wep[_-]?key\d?|cookie|authorization|credential|session[_-]?id|otp|pin)s?"?)(\s*(?:[:=]|\bis\b|\bwas\b)\s*)("[^"]*"|'[^']*'|[^\s",;&}|]+)"#,
            secret,
        );
        add(&["--"], r#"(?i)(--?[a-z-]*(?:password|passwd|passphrase|token|secret|key|psk|pin))(\s+)("[^"]*"|'[^']*'|[^\s"'-][^\s"']*)"#, secret);
        add(&["code", "pin", "passkey", "otp"], r"(?i)(\b[a-z]+\s+)?\b(codes?|pin|passkey|otp)\b(\W{0,3}(?:is\s+)?)(\d[\d -]{2,10}\d)\b", code);
        add(&["code"], r"(\b[A-Za-z]+\s+)?\b([Cc]ode)\b(\W{0,3}(?:is\s+)?)([A-Z0-9]{4,}(?:-[A-Z0-9]+)*)\b", code);
        add(&["sk-", "gh", "github_pat_", "xox", "akia", "eyj", "aiza"], r"\b(?:sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_\w{20,}|xox[abprs]-[A-Za-z0-9-]{10,}|AKIA[0-9A-Z]{16}|eyJ[A-Za-z0-9_-]{10,}(?:\.[A-Za-z0-9_-]+)*|AIza[0-9A-Za-z_-]{30,})", |_| "[key]".into());
        add(&[], r"[A-Za-z0-9+_=]{40,}", long_key);
        add(&["7656119"], r"\b7656119\d{10}\b", |_| "[steam-id]".into());
        add(&["ssid"], r#"(?i)(ssid[\s:=]+)("[^"]*"|'[^']*'|[^\s"'\[]\S*)"#, |c| format!("{}[name]", g(c, 1)));
        add(&["'", "\"", "“"], r#"(?i)\b(access point|network|wi-?fi|connection|hotspot|added|device)(\s*[:=]?\s*)(?:'[^'\n]*'|"[^"\n]*"|“[^”\n]*”)"#, |c| format!("{}{}[name]", g(c, 1), g(c, 2)));
        // (a headset or a phone is called after somebody as it comes: "input: Chris's AirPods (AVRCP) as …")
        add(&["'s ", "’s "], r"\b([A-Z][A-Za-z-]*)(['’]s\s+(?i:airpods|iphone|ipad|galaxy|pixel|phone|tablet|watch|buds|earbuds|headphones|headset|speaker|macbook|laptop|computer|pc)\b)", |c| {
            if ["Hearth", "Brackhorn"].contains(&g(c, 1)) { g(c, 0).into() } else { format!("[name]{}", g(c, 2)) }
        });
        add(&[":"], r"\b(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}\b", |_| "[hardware address]".into());
        add(&["."], r"\b\d{1,3}(?:\.\d{1,3}){3}\b", address);
        add(&["/home/"], r#"(?:/var|/data)?/home/[^/\s"'|:;,<>()]+"#, |_| "~".into());
        add(&["~/"], r#"~/([^./\s"'|:;,<>()\[\]][^/"'|:;<>()\[\]]*)(/[^"'|:;<>()\[\]]*)?"#, home_file);
        add(&["/run/media/", "/var/mnt/"], r#"(/run/media/|/var/mnt/)([^/\s"'|:;,<>()]+)/([^"'|:;<>()]+)"#, |c| {
            let (name, after) = own_file(g(c, 3));
            format!("{}{}/{name}{after}", g(c, 1), g(c, 2))
        });
        v
    })
}

pub fn clean(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    let mut t = text.to_string();
    let mut again = false;
    for r in rules() {
        // (a home folder becomes "~" on the way, which the rule after it looks for)
        if !(r.hints.is_empty() || again && r.hints[0] == "~/" || r.hints.iter().any(|h| low.contains(h))) {
            continue;
        }
        again |= r.hints.first() == Some(&"/home/");
        if let std::borrow::Cow::Owned(n) = r.re.replace_all(&t, |c: &Captures| (r.with)(c)) {
            t = n;
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (what somebody's program says, what mustn't be left of it)
    const NEVER: &[(&str, &str)] = &[
        ("password=hunter22", "hunter22"),
        ("Password: \"correct horse battery\"", "horse"),
        ("the password is hunter22", "hunter22"),
        ("smb-password 'my own words' for --password secretword", "secretword"),
        ("{\"password\":\"p4ss\",\"name\":\"x\"}", "p4ss"),
        ("psk=0123456789abcdef", "0123456789abcdef"),
        ("wpa_supplicant: wpa-psk: swordfish9", "swordfish9"),
        ("802-1x.password=work-words", "work-words"),
        ("refresh_token: 1//0abcDEF", "0abcDEF"),
        ("X-Api-Key: abcdef123", "abcdef123"),
        ("Authorization: Bearer abc.def-ghi_jkl", "abc.def"),
        ("Cookie: sid=31d4d96e407aad42", "31d4d96e"),
        ("encryption_key = 'k k k'", "k k"),
        ("your sign-in code is 123456", "123456"),
        ("Steam Guard code: 5R7KQ", "5R7KQ"),
        ("pairing PIN 0451", "0451"),
        ("enter passkey 123 456 on the phone", "456"),
        ("device code WDJB-MJHT", "WDJB"),
        ("key sk-ant-api03-abcdefghijklmnop", "abcdefghijkl"),
        ("ghp_abcdefghijklmnopqrstuvwxyz0123456789", "abcdefghij"),
        ("jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0.SflKxw", "SflKxw"),
        ("-----BEGIN OPENSSH PRIVATE KEY----- b3BlbnNz", "b3BlbnNz"),
        ("blob QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVphYmNkZWZnaGlqa2w1", "QUJDREVG"),
        ("opened https://example.org/private?id=5", "private"),
        ("GET http://bank.example/account", "account"),
        ("looked at www.some-place.example/page", "some-place"),
        ("getaddrinfo mail.secretplace.com failed", "secretplace"),
        ("magnet:?xt=urn:btih:abc", "btih"),
        ("claude://login?code=zzz9", "zzz9"),
        ("rclone sftp://chris:words@nas/backup", "words"),
        ("mail to mom@example.net", "mom@"),
        ("signed in as 76561198000000001", "76561198000000001"),
        ("ssid=\"The Smiths\" key_mgmt", "Smiths"),
        ("SSID: SmithFamily5G", "SmithFamily"),
        ("Activation: (wifi) connection 'Smith Home' started", "Smith"),
        ("device “Chris's AirPods” connected", "AirPods"),
        ("input: Chris's AirPods (AVRCP) as /devices/virtual/input/input21", "Chris"),
        ("Mary’s iPhone is gone", "Mary"),
        ("wlan0: associated with 3c:28:6d:aa:bb:cc", "aa:bb"),
        ("answered from 93.184.216.34", "93.184"),
        ("/home/chris/Documents/Divorce/letter to lawyer.odt: no room", "lawyer"),
        ("couldn't open /home/chris/Documents/my diary.txt", "diary"),
        ("/var/home/chris/Tax 2025/w2.pdf", "Tax"),
        ("thumbnail of /home/chris/Pictures/beach day/img one", "beach"),
        ("/data/home/chris/secret plans.odt", "plans"),
        ("copied /run/media/D/Family/kids first day.jpg", "kids"),
        ("file:///home/chris/Downloads/invoice 77.pdf opened", "invoice"),
    ];

    #[test]
    fn nothing_that_may_never_be_written_is_left() {
        for &(said, never) in NEVER {
            let t = clean(said);
            assert!(!t.contains(never), "{said:?} became {t:?}, which still has {never:?}");
            // (and cleaned twice it's the same: Send logs cleans again)
            assert_eq!(clean(&t), t, "{said:?}");
        }
    }

    #[test]
    fn what_a_fault_needs_stays() {
        for said in [
            "hearth-sys stopped (exit status: 1); starting it again in 250 ms",
            "exit code 1234, error code: 1067",
            "asked: org.freedesktop.login1.power-off by quickshell",
            "the password is wrong",
            "a password is needed",
            "nvme0n1: 1000204886016 bytes, serial number is known",
            "usb 2-3: new SuperSpeed USB device number 3 using xhci_hcd",
            "sha256 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            "6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000a1 is on /dev/nvme0n1p2",
            "listening on 192.168.1.20 and 127.0.0.1",
            "/usr/share/nimbus/desktop/shell/DeviceWatch.qml:35 didn't load",
            "read ~/.config/nimbus/session.conf",
            "~/Documents is full",
            "steam://rungameid/1086940",
            "keyboard layout: us to de",
            "input: Xbox Wireless Controller as /devices/virtual/input/input22",
            "it's the PC's own speaker",
        ] {
            assert_eq!(clean(said), said);
        }
        assert_eq!(clean("/home/chris/Documents/a b.odt couldn't be opened"), "~/Documents/….odt couldn't be opened");
        assert_eq!(clean("/run/media/D/x/y.jpg: I/O error"), "/run/media/D/….jpg: I/O error");
        assert_eq!(clean("chris is /home/chris"), "chris is ~");
    }

    #[test]
    fn a_line_is_cleaned_quickly() {
        let long = "2.345 a line like any other, from a service that has something to say about /usr/lib/x and 3 of 5 things ".repeat(3);
        let t = std::time::Instant::now();
        for _ in 0..2000 {
            clean(&long);
        }
        // (without the release build's speed: a hundredth of this there)
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }
}
