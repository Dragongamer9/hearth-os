//! What a pairing that failed says, in plain words (red flag 20: never a raw code).
//!
//! The owner, Dec 5: his laptop said "That PC didn't take this device (Other(NoRootNode))" for chris-hearth with every
//! check green. `NoRootNode` is Moonlight's client finding no answer in what the PC's streamer (Sunshine) sent back:
//! an empty reply, usually because the streamer dropped the request (it was still busy with an earlier pairing, it
//! restarted, or it isn't Sunshine answering at that port). The words below say what happened and what to try.

/// The words for a pairing that failed: `raw` is Moonlight's error, `pc` the PC's name.
pub fn failed(raw: &str, pc: &str) -> String {
    let r = raw.to_ascii_lowercase();
    let has = |k: &[&str]| k.iter().any(|w| r.contains(w));
    if has(&["norootnode", "xml", "unexpected end", "empty", "invalid response", "parse"]) {
        format!("{pc}'s game streamer gave back an empty answer while letting this device in. It may still be busy with an earlier try. Try again in a moment; if it keeps happening, restart Remote play on {pc} (Settings › Remote play & desktop).")
    } else if has(&["refused", "connectionrefused"]) {
        format!("{pc}'s game streamer isn't running. On {pc}, turn on Remote play (Settings › Remote play & desktop), then Try again.")
    } else if has(&["timed out", "timedout", "timeout"]) {
        format!("{pc} took too long to answer. Check it's awake and on Tailscale, then Try again.")
    } else if has(&["pin", "wrongpin", "incorrect"]) {
        format!("{pc} didn't accept the PIN Hearth Link handed over. Try again; a new PIN is made each time.")
    } else if has(&["already", "busy", "in progress"]) {
        format!("{pc} is already letting another device in. Wait a moment, then Try again.")
    } else if has(&["certificate", "cert", "tls", "ssl"]) {
        format!("{pc}'s game streamer has a new key, so this device has to be let in again. Try again.")
    } else {
        format!("{pc} didn't let this device in. Check Remote play is on there, then Try again.")
    }
}

/// The PC's name for a person: its Hearth Link name, else its Tailscale name ("chris-hearth" from
/// "ts:chris-hearth.tail1234.ts.net"), else its address's name; never Hearth Link's long id (the owner, Dec 5: the
/// message named his PC "3b96ff9f6306…").
pub fn pc_word(id: &str, link_name: Option<&str>, addr: &str) -> String {
    let looks_like_id = |s: &str| s.len() >= 24 && s.chars().all(|c| c.is_ascii_hexdigit());
    if let Some(n) = link_name.map(str::trim).filter(|n| !n.is_empty() && !looks_like_id(n)) {
        return n.to_string();
    }
    for cand in [id.strip_prefix("ts:").unwrap_or(""), addr] {
        let first = cand.trim_end_matches('.').split('.').next().unwrap_or("");
        let is_ip = cand.parse::<std::net::IpAddr>().is_ok() || cand.trim_matches(|c| c == '[' || c == ']').parse::<std::net::IpAddr>().is_ok();
        if !first.is_empty() && !is_ip && !looks_like_id(first) && !first.chars().all(|c| c.is_ascii_digit()) {
            return first.to_string();
        }
    }
    "That PC".to_string()
}

/// True when words for a person still hold a code meant for programs (the test that keeps them out).
pub fn looks_raw(words: &str) -> bool {
    words.contains("Other(") || words.contains("Err(") || words.contains("Some(") || words.contains("::") || words.contains("NoRootNode") || words.contains("os error")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owners_norootnode_is_plain_words_with_what_to_do() {
        let w = failed("Other(NoRootNode)", "chris-hearth");
        assert!(!looks_raw(&w), "{w}");
        assert!(w.contains("chris-hearth") && w.contains("empty answer") && w.contains("Try again"), "{w}");
    }

    #[test]
    fn every_kind_of_failure_says_what_to_try_and_never_a_code() {
        for raw in [
            "Other(NoRootNode)",
            "Io(Os { code: 111, kind: ConnectionRefused, message: \"Connection refused\" })",
            "Io(Custom { kind: TimedOut, error: \"timed out\" })",
            "IncorrectPin",
            "Other(PairingAlreadyInProgress)",
            "Tls(InvalidCertificate(UnknownIssuer))",
            "Something(NeverSeen { x: 1 })",
            "",
        ] {
            let w = failed(raw, "Nvidia PC");
            assert!(!looks_raw(&w), "{raw} -> {w}");
            assert!(w.contains("Nvidia PC") && w.contains("Try again"), "{raw} -> {w}");
        }
    }

    #[test]
    fn the_pc_is_named_never_by_its_hearth_link_id() {
        let hex = "3b96ff9f6306fed1323bb6c204cf338381c7c9926a0df317381052e51e2ba3ce";
        assert_eq!(pc_word(hex, Some("Nvidia PC"), "100.72.99.97"), "Nvidia PC");
        assert_eq!(pc_word(hex, None, "chris-hearth.tail0e2082.ts.net"), "chris-hearth");
        assert_eq!(pc_word(hex, None, "100.72.99.97"), "That PC", "an address isn't a name");
        assert_eq!(pc_word(hex, Some(hex), "fd7a:115c::1"), "That PC");
        assert_eq!(pc_word("ts:chris-hearth.tail0e2082.ts.net.", None, "100.72.99.97"), "chris-hearth");
        let w = failed("Other(NoRootNode)", &pc_word(hex, None, "100.72.99.97"));
        assert!(!w.contains(hex) && w.contains("That PC"), "{w}");
    }

    #[test]
    fn raw_codes_are_caught() {
        assert!(looks_raw("That PC didn't take this device (Other(NoRootNode))"));
        assert!(!looks_raw("chris-hearth took too long to answer. Try again."));
    }
}
