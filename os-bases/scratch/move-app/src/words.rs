//! What the pages say, from what was really found (boards 100 to 106). Nothing is said that wasn't.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sign {
    Yes,
    Mind,
    No,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pic {
    Drive,
    Pc,
    Lock,
    Set,
    Back,
    Down,
    Power,
    Person,
    Ok,
    Web,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub pic: Pic,
    pub title: String,
    pub text: String,
    pub sign: Option<Sign>,
}
pub fn line(pic: Pic, title: impl Into<String>, text: impl Into<String>, sign: Option<Sign>) -> Line {
    Line { pic, title: title.into(), text: text.into(), sign }
}

/// "310 GB", "4.4 GB", "800 MB".
pub fn size(b: u64) -> String {
    let g = b as f64 / 1e9;
    match g {
        g if g >= 10.0 => format!("{g:.0} GB"),
        g if g >= 1.0 => format!("{g:.1} GB"),
        _ => format!("{} MB", b / 1_000_000),
    }
}

fn n(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0)
}

/// What's in the way, if anything is (Secure Boot has its own page).
pub fn stops(v: &Value) -> Vec<String> {
    let mut s: Vec<String> = v["look"]["stops"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
    if let Some(e) = v["offerError"].as_str() {
        let mut c = e.chars();
        s.push(c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + ".");
    } else if !v["offer"].is_object() {
        s.push("Brackhorn can’t be got this way right now. Nothing was changed.".into());
    }
    if v["look"]["disk"].is_null() && s.is_empty() {
        s.push("Hearth OS couldn’t be found on a drive of this PC.".into());
    }
    s
}

pub fn card(names: &[String], v: &Value) -> String {
    let vendor = |c: &Value| match c["vendor"].as_str() { Some("1002") => "AMD graphics", Some("10de") => "Nvidia graphics", Some("8086") => "Intel graphics", _ => "graphics" };
    if names.is_empty() { v["parts"]["cards"].as_array().and_then(|c| c.first()).map_or("no graphics card found".into(), |c| vendor(c).into()) } else { names.join(", ") }
}

/// "AMD Ryzen 7 5700X 8-Core Processor" is "Ryzen 7 5700X".
pub fn cpu(s: &str) -> String {
    let s = s.replace("(R)", "").replace("(TM)", "");
    let s = s.split(" @").next().unwrap_or("").split(" with ").next().unwrap_or("");
    let w: Vec<&str> = s.split_whitespace().filter(|w| !["AMD", "Intel", "CPU", "Processor", "Gen"].contains(w) && !w.ends_with("-Core") && !w.ends_with("th")).collect();
    w.join(" ")
}

/// Board 101: the PC was looked at and is ready.
pub fn check(v: &Value, cards: &[String]) -> Vec<Line> {
    let l = &v["look"];
    let p = &v["parts"];
    let known = p["cards"].as_array().is_some_and(|c| !c.is_empty() && c.iter().all(|c| c["known"] == true));
    let mut more = vec![cpu(p["cpu"].as_str().unwrap_or("")), card(cards, v)];
    for (k, w) in [("sound", "sound"), ("network", "network")] {
        if p[k] == true {
            more.push(w.into());
        }
    }
    more.retain(|m| !m.is_empty());
    let take = n(&l["take"]);
    let stays: Vec<&Value> = l["stays"].as_array().into_iter().flatten().collect();
    vec![
        line(Pic::Drive, "Room on the drive", if take > 0 { format!("{} free. Brackhorn takes {} of it.", size(n(&l["free"])), size(take)) } else { format!("{} free. Brackhorn goes in room that nothing uses.", size(n(&l["free"]))) }, Some(Sign::Yes)),
        line(Pic::Pc, "The parts in this PC", more.join(", "), Some(if known { Sign::Yes } else { Sign::Mind })),
        line(Pic::Lock, "Secure Boot", "Off, as it has to be", Some(Sign::Yes)),
        match stays.as_slice() {
            [] => line(Pic::Set, "What doesn’t come along", "Everything that was found comes along.", Some(Sign::Yes)),
            s => line(Pic::Set, "What doesn’t come along", s.iter().filter_map(|x| x["title"].as_str()).collect::<Vec<_>>().join(", "), None),
        },
    ]
}

/// "Read more": each thing with its words.
pub fn stays(v: &Value) -> Vec<Line> {
    v["look"]["stays"].as_array().into_iter().flatten().map(|x| line(Pic::Set, x["title"].as_str().unwrap_or(""), x["text"].as_str().unwrap_or(""), Some(if x["kind"] == "mid" { Sign::Mind } else { Sign::No }))).collect()
}

/// How long it still takes, worked out from how fast it went.
pub fn left(from: u64, done: u64, all: u64, secs: f32) -> String {
    if done <= from || secs < 4.0 || all <= done {
        return String::new();
    }
    let min = ((all - done) as f32 / ((done - from) as f32 / secs) / 60.0 - 0.05).ceil() as u32;
    match min { 0 | 1 => ", about a minute left".into(), m if m > 90 => format!(", about {} hours left", m.div_ceil(60)), m => format!(", about {m} minutes left") }
}

/// How the last try went, for the page after it: its title, what it says, its lines. None: there's nothing to say.
pub fn after(a: &Value, cards: &[String]) -> Option<(&'static str, &'static str, Vec<Line>, bool)> {
    let beside = a["state"] == "beside";
    let gpu = if cards.is_empty() { String::new() } else { format!(" ({})", cards.join(", ")) };
    let same = line(Pic::Ok, "Everything is as it was", "Your files, games and settings weren’t changed.", None);
    let log = line(Pic::Web, "Send the log", "So it can be mended for this PC. Personal details are taken out first.", None);
    let why = a["result"]["why"].as_str().map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + "." });
    Some(match (beside, a["up"].as_bool()) {
        (true, Some(true)) => ("You’re back on Hearth OS", "Brackhorn is still on this PC, beside this one. Start it again when you like.", vec![same, line(Pic::Back, "To stay with Brackhorn", "Start it, sign in, and press “Keep using this one”.", None), log], true),
        (true, _) => ("You’re back on Hearth OS", "Brackhorn didn’t get as far as the screen, so this PC started Hearth OS again.", vec![same, line(Pic::Set, "What happened", format!("It was set up, and stopped before its screen came up{gpu}."), None), log], true),
        (false, _) if why.is_some() => ("You’re back on Hearth OS", "Brackhorn couldn’t be set up, so this PC started Hearth OS again.", vec![same, line(Pic::Set, "What happened", why.unwrap_or_default(), None), log], false),
        (false, _) if a["stopped"] == true => ("You’re back on Hearth OS", "Setting up Brackhorn stopped partway, so this PC started Hearth OS again.", vec![same, line(Pic::Set, "What happened", "It stopped before it was done: the power went, or the PC was turned off. It can go on from there.", None), log], false),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn pc() -> Value {
        json!({"secureBoot": false, "offer": {"version": "1.0.3", "size": 2_300_000_000u64}, "parts": {"cpu": "AMD Ryzen 7 5700 8-Core Processor", "cards": [{"vendor": "1002", "known": true}], "sound": true, "network": true},
            "look": {"disk": "/dev/nvme0n1", "free": 310_000_000_000u64, "take": 37_000_000_000u64, "stops": [], "stays": [{"kind": "no", "title": "2 packages you added (.deb)", "text": "htop, vlc"}]}})
    }

    #[test]
    fn a_ready_pc_says_what_was_found() {
        let l = check(&pc(), &["Radeon RX 6750 XT".into()]);
        assert_eq!(l[0].text, "310 GB free. Brackhorn takes 37 GB of it.");
        assert_eq!(l[1].text, "Ryzen 7 5700, Radeon RX 6750 XT, sound, network");
        assert!(stops(&pc()).is_empty());
        let mut v = pc();
        v["parts"]["cards"] = json!([]);
        assert_eq!(check(&v, &[])[1].sign, Some(Sign::Mind), "a card nobody knows isn't ticked");
    }

    #[test]
    fn without_the_list_or_the_internet_it_says_so() {
        let mut v = pc();
        v["offer"] = Value::Null;
        assert_eq!(stops(&v).len(), 1);
        v["offerError"] = "the Store's list couldn't be got".into();
        assert!(stops(&v)[0].starts_with("The Store's list"));
    }

    #[test]
    fn how_it_went_is_told_apart() {
        let t = |a: Value| after(&a, &[]).map(|x| (x.1, x.3));
        assert!(t(json!({"state": "beside", "up": false})).unwrap().0.contains("as far as the screen"));
        assert!(t(json!({"state": "beside", "up": true})).unwrap().0.contains("still on this PC"));
        assert!(t(json!({"state": "new", "result": {"ok": false, "why": "x"}})).unwrap().0.contains("couldn’t be set up"));
        assert!(t(json!({"state": "stopped", "stopped": true})).unwrap().0.contains("partway"));
        assert_eq!(t(Value::Null), None);
    }

    #[test]
    fn sizes_and_time() {
        assert_eq!((size(310_400_000_000), size(2_260_000_000), size(800_000_000)), ("310 GB".into(), "2.3 GB".into(), "800 MB".into()));
        assert_eq!(left(0, 1_000, 2_000, 60.0), ", about a minute left");
        assert_eq!(left(0, 0, 2_000, 60.0), "");
        assert_eq!(cpu("Intel(R) Core(TM) i7-14700F CPU @ 2.10GHz"), "Core i7-14700F");
    }
}
