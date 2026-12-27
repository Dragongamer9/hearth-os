//! The look before the new Hearth goes beside Hearth OS on Debian (docs/mockups/move-from-debian/2-the-look.png, 2b): what `hearth-move look` really
//! found, in the page's words. Nothing here is guessed: a line is there when what it says was found, with its real number.

use crate::gb;
use serde_json::{json, Value};

/// A line: what's at its start, and its words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sign {
    Yes,
    Mind,
    No,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub sign: Sign,
    pub title: String,
    pub text: String,
}
fn line(sign: Sign, title: impl Into<String>, text: impl Into<String>) -> Line {
    Line { sign, title: title.into(), text: text.into() }
}

/// What can be done with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Can {
    /// The new Hearth can go beside it.
    Move,
    /// It stopped partway (a power cut): it can go on, or be taken out.
    GoOn,
    /// The new Hearth is there already: it can be started once more, or taken out.
    There,
    /// A home server: not yet (the owner decides about "anyway").
    Server,
    /// Something is in the way.
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub can: Can,
    pub title: String,
    pub lead: String,
    pub comes: Vec<Line>,
    pub side_title: &'static str,
    pub side: Vec<Line>,
    pub model: String,
    /// Bytes: what's used now, what's free after, and what the new Hearth gets.
    pub used: u64,
    pub left: u64,
    pub takes: u64,
    pub free: u64,
}

fn count(n: u64, one: &str, many: &str) -> Option<String> {
    (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }))
}

fn names<'a>(v: impl Iterator<Item = &'a str>) -> String {
    v.collect::<Vec<_>>().join(", ")
}

pub fn page(s: &Value) -> Page {
    let list = |k: &str| s[k].as_array().cloned().unwrap_or_default();
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let c = &s["comes"];
    let stops: Vec<String> = list("stops").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let server = s["serverStarts"].is_string();
    let others: Vec<&String> = stops.iter().filter(|x| !x.starts_with("This PC is a home server")).collect();
    let can = match s["state"].as_str() {
        Some("beside") => Can::There,
        _ if !others.is_empty() => Can::Not,
        _ if server => Can::Server,
        Some("stopped") => Can::GoOn,
        _ => Can::Move,
    };

    let mut comes = Vec::new();
    if c.is_object() {
        comes.push(line(Sign::Yes, "Your files and games, where they are", "Both use the same ones. Nothing is copied or moved."));
        let people = list("people");
        let who = names(people.iter().map(|p| p["full"].as_str().filter(|f| !f.is_empty()).or(p["name"].as_str()).unwrap_or("")));
        comes.push(line(Sign::Yes, if people.len() == 1 { "You and your password" } else { "All of you and your passwords" }, format!("{who} · the way you sign in stays")));
        comes.push(line(Sign::Yes, "Your settings, looks and saved passwords", "A copy of how they are now is kept for going back"));
        let things: Vec<String> = [count(n(&c["networks"]), "Wi-Fi network", "Wi-Fi networks"), count(n(&c["bluetooth"]), "Bluetooth device", "Bluetooth devices"), count(n(&c["printers"]), "printer", "printers")].into_iter().flatten().collect();
        comes.push(if things.is_empty() { line(Sign::Yes, "The PC's name and time zone", format!("{} · {}", c["name"].as_str().unwrap_or(""), c["timezone"].as_str().unwrap_or(""))) } else { line(Sign::Yes, things.join(", "), "Also the PC's name and time zone") });
        if c["browser"] == true {
            comes.push(line(Sign::Yes, "Your browser, as a copy", "What you add in it stays in the new Hearth if you go back"));
        }
        if let Some(t) = count(n(&c["flathubApps"]), "app from Flathub, in the version you have", "apps from Flathub, in the version you have") {
            comes.push(line(Sign::Yes, t, if n(&c["flathubApps"]) == 1 { "Its updates wait until you've chosen which Hearth to keep" } else { "Their updates wait until you've chosen which Hearth to keep" }));
        }
        if let Some(t) = list("server").iter().find(|x| x["name"].as_str().is_some_and(|n| n.starts_with("What the server apps keep"))) {
            comes.push(line(Sign::Yes, "What your server apps keep, as a copy", format!("Hardly any room now, up to {} more as it changes. New things stay here if you go back.", small(n(&t["bytes"])))));
        }
        if let Some(t) = count(n(&c["deckyPlugins"]), "plugin", "plugins") {
            comes.push(line(Sign::Yes, format!("Decky and its {t}"), "Both use the same ones"));
        }
    }

    let stays: Vec<Line> = list("stays").iter().map(|x| line(if x["kind"] == "mid" { Sign::Mind } else { Sign::No }, x["title"].as_str().unwrap_or(""), x["text"].as_str().unwrap_or(""))).collect();
    let (side_title, side) = match can {
        Can::Not => ("What's in the way", others.iter().map(|x| line(Sign::No, "", x.as_str())).collect()),
        Can::Server => {
            let parts = list("serverApps");
            let (yes, no): (Vec<&Value>, Vec<&Value>) = parts.iter().partition(|p| p["starts"] == true);
            let mut v = vec![line(Sign::Yes, "Your home server starts here too, with the same settings", "Nothing is open to your network that isn't open now")];
            if !yes.is_empty() {
                v.push(line(Sign::Yes, names(yes.iter().filter_map(|p| p["name"].as_str())), "With their data, people and passwords"));
            }
            // (those that can't for the same reason are one line)
            let mut why: Vec<(String, Vec<&str>)> = Vec::new();
            for p in no {
                let (w, name) = (p["why"].as_str().unwrap_or("").to_string(), p["name"].as_str().unwrap_or(""));
                match why.iter_mut().find(|x| x.0 == w) {
                    Some(x) => x.1.push(name),
                    None => why.push((w, vec![name])),
                }
            }
            v.extend(why.into_iter().map(|(w, n)| line(Sign::No, n.join(", "), if w.contains(':') { w } else { format!("{w}. {} on the Hearth you have now.", if n.len() == 1 { "It stays" } else { "They stay" }) })));
            v.extend(stays);
            ("Your home server", v)
        }
        _ if stays.is_empty() => ("What doesn't come along", vec![line(Sign::Yes, "Nothing stays behind", "Everything that was found comes along")]),
        _ => ("What doesn't come along", stays),
    };
    let cant = list("serverApps").iter().filter(|p| p["starts"] != true).count();
    let (title, lead) = match can {
        Can::Move => ("This PC is ready for the new Hearth".to_string(), "It goes beside the Hearth OS you have now. That one keeps starting until you say “Keep using this one”.".to_string()),
        Can::GoOn => ("The new Hearth isn't all there yet".into(), "It stopped partway, maybe when the power went. Your files are as they were. It can go on from where it was, or be taken out again.".into()),
        Can::There => ("The new Hearth is on this PC already".into(), "It's beside the Hearth OS you had. It can be started once more, or taken out again.".into()),
        Can::Server => (
            "This PC is a home server".into(),
            match cant {
                0 => "Not all of it was tried on the new Hearth yet, so we'd leave this PC as it is for now.".into(),
                1 => "One part of it can't run on the new Hearth yet, so we'd leave this PC as it is for now.".into(),
                n => format!("{} parts of it can't run on the new Hearth yet, so we'd leave this PC as it is for now.", ["Two", "Three", "Four", "Five", "Six"].get(n - 2).map_or(n.to_string(), |w| w.to_string())),
            },
        ),
        Can::Not => ("This PC isn't ready for the new Hearth".into(), "Nothing was changed. When what's below is out of the way, look again.".into()),
    };
    let (size, free, takes) = (n(&s["size"]), n(&s["free"]), n(&s["take"]));
    Page { can, title, lead, comes, side_title, side, model: s["model"].as_str().filter(|m| !m.is_empty()).unwrap_or("this drive").into(), used: size.saturating_sub(free), left: free.saturating_sub(takes), takes, free }
}

/// "84 GB", and "less than 1 GB" for the little ones.
fn small(b: u64) -> String {
    if b < 1_000_000_000 { "1 GB".into() } else { gb(&json!(b)) }
}

impl Page {
    pub fn room(&self) -> String {
        // (in whole GB what's free now, less the new Hearth's part, has to be what's free after)
        const G: u64 = 1_000_000_000;
        let whole = |b: u64| (b + G / 2) / G;
        let after = if self.free >= 10 * G { whole(self.free).saturating_sub(whole(self.takes)) * G } else { self.left };
        if self.takes > 0 { format!("{} free now, {} after", gb(&json!(self.free)), gb(&json!(after))) } else { format!("{} free, and it stays so", gb(&json!(self.free))) }
    }
    pub fn new_room(&self) -> String {
        if self.takes > 0 { format!("The new Hearth, {}", gb(&json!(self.takes))) } else { "The new Hearth, in room that nothing uses".into() }
    }
}

/// What a pretend PC says, for the pictures and the tests: the board's own example.
pub fn example(server: bool) -> Value {
    let g = 1_000_000_000u64;
    let mut v = json!({"model": "Samsung SSD 980 PRO 1TB", "disk": "/dev/nvme0n1", "id": "a", "uuid": "u", "state": "new", "size": 958 * g, "free": 412 * g, "take": 37 * g,
        "people": [{"name": "chris", "full": "Chris", "admin": true}], "stops": [],
        "comes": {"networks": 3, "bluetooth": 4, "printers": 1, "browser": true, "flathubApps": 12, "deckyPlugins": 4, "name": "tower", "timezone": "America/Chicago"},
        "stays": [{"kind": "mid", "title": "2 apps from the Hearth Store", "text": "Get them again: Bottles, OBS. Their settings are there."}, {"kind": "no", "title": "1 package you added (.deb)", "text": "htop"}]});
    if server {
        v["stays"] = json!([]);
        v["comes"]["deckyPlugins"] = 0.into();
        v["stops"] = json!(["This PC is a home server: server apps (Immich)."]);
        v["serverStarts"] = "Your home server starts here too, with the same settings. Nothing is open to your network that isn't open now.".into();
        v["server"] = json!([{"name": "What the server apps keep, as a copy", "bytes": 84 * g}]);
        let part = |n: &str, why: &str| json!({"name": n, "starts": why.is_empty(), "why": why});
        v["serverApps"] = json!([part("Shared folders", ""), part("Vaultwarden", ""), part("Jellyfin", ""), part("Nextcloud", ""), part("Immich", "Didn't start when it was tried"), part("Your UPS", "Not in the new Hearth yet: only the one you have now turns off in time")]);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_says_what_the_board_says_for_the_boards_pc() {
        let p = page(&example(false));
        assert_eq!((p.can, p.title.as_str(), p.lead.as_str()), (Can::Move, "This PC is ready for the new Hearth", "It goes beside the Hearth OS you have now. That one keeps starting until you say “Keep using this one”."));
        let t: Vec<&str> = p.comes.iter().map(|l| l.title.as_str()).collect();
        assert_eq!(t, ["Your files and games, where they are", "You and your password", "Your settings, looks and saved passwords", "3 Wi-Fi networks, 4 Bluetooth devices, 1 printer", "Your browser, as a copy", "12 apps from Flathub, in the version you have", "Decky and its 4 plugins"]);
        assert_eq!(p.comes[1].text, "Chris · the way you sign in stays");
        assert_eq!((p.side_title, p.side[0].sign, p.side[1].sign, p.side[1].text.as_str()), ("What doesn't come along", Sign::Mind, Sign::No, "htop"));
        assert_eq!((p.room().as_str(), p.new_room().as_str()), ("412 GB free now, 375 GB after", "The new Hearth, 37 GB"));
        let mut v = example(false);
        (v["free"], v["take"]) = (64_400_000_000u64.into(), 36_600_000_000u64.into());
        assert_eq!((page(&v).room().as_str(), page(&v).new_room().as_str()), ("64 GB free now, 27 GB after", "The new Hearth, 37 GB"));
        let p = page(&example(true));
        assert_eq!((p.can, p.title.as_str(), p.lead.as_str()), (Can::Server, "This PC is a home server", "Two parts of it can't run on the new Hearth yet, so we'd leave this PC as it is for now."));
        let t: Vec<(&str, &str)> = p.side.iter().map(|l| (l.title.as_str(), l.text.as_str())).collect();
        assert_eq!(t, [("Your home server starts here too, with the same settings", "Nothing is open to your network that isn't open now"), ("Shared folders, Vaultwarden, Jellyfin, Nextcloud", "With their data, people and passwords"),
            ("Immich", "Didn't start when it was tried. It stays on the Hearth you have now."), ("Your UPS", "Not in the new Hearth yet: only the one you have now turns off in time")]);
        assert_eq!(p.comes.last().unwrap().text, "Hardly any room now, up to 84 GB more as it changes. New things stay here if you go back.");
    }

    #[test]
    fn what_was_not_found_is_not_said() {
        let mut v = example(false);
        v["comes"] = json!({"networks": 0, "bluetooth": 1, "printers": 0, "browser": false, "flathubApps": 0, "deckyPlugins": 0, "name": "x", "timezone": "UTC"});
        v["stays"] = json!([]);
        v["take"] = 0.into();
        let p = page(&v);
        assert_eq!(p.comes.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Your files and games, where they are", "You and your password", "Your settings, looks and saved passwords", "1 Bluetooth device"]);
        assert_eq!((p.side[0].title.as_str(), p.room().as_str()), ("Nothing stays behind", "412 GB free, and it stays so"));
    }

    #[test]
    fn what_is_in_the_way_is_said_and_a_move_isnt_offered() {
        let mut v = example(true);
        v["stops"] = json!(["This PC is a home server: x.", "Hearth OS on it is asleep. Start it, and turn it off."]);
        let p = page(&v);
        assert_eq!((p.can, p.side.len(), p.side[0].text.contains("asleep")), (Can::Not, 1, true));
        for (state, can) in [("beside", Can::There), ("stopped", Can::GoOn), ("new", Can::Move)] {
            let mut v = example(false);
            v["state"] = state.into();
            assert_eq!(page(&v).can, can);
        }
        assert_eq!(page(&json!({"stops": ["The drive can't be read."]})).can, Can::Not);
    }
}
