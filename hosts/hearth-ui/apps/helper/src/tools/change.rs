//! The tools that change this PC. Each has a plan (what it would do, with what's there now, and how to take it back)
//! and a run; both are only called through `tools::make_change` and `tools::undo`.

use super::Plan;
use crate::journal::Undo;
use crate::steam;
use serde_json::{json, Value};
use std::path::PathBuf;

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| format!("\"{key}\" is missing"))
}

/// A Steam id is digits; a Proton's name is letters, digits, dots, dashes and underscores ("default": Steam's own).
fn checked<'a>(args: &'a Value) -> Result<(&'a str, &'a str), String> {
    let app = text(args, "app")?;
    let tool = text(args, "tool")?;
    if !app.chars().all(|c| c.is_ascii_digit()) || app.len() > 12 {
        return Err(format!("\"{app}\" isn't a Steam game's id (steam_games lists them)"));
    }
    if tool.len() > 80 || !tool.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return Err(format!("\"{tool}\" isn't a Proton's name as Steam writes it (like proton_10 or GE-Proton9-20)"));
    }
    Ok((app, tool))
}

/// The Steam folder that holds the settings (the first with a config.vdf).
fn settings_root() -> Result<PathBuf, String> {
    steam::roots().into_iter().find(|r| r.join("config/config.vdf").is_file()).ok_or_else(|| "Steam isn't set up for this person on this PC (it has no settings file yet: start it once)".to_string())
}

fn shown(tool: &str) -> String {
    if tool == "default" { "Steam's own pick".into() } else { tool.to_string() }
}

pub fn steam_set_proton_plan(args: &Value) -> Result<Plan, String> {
    let (app, tool) = checked(args)?;
    let root = settings_root()?;
    let roots = vec![root];
    let now = steam::mapping(&roots).into_iter().find(|(a, _)| a == app).map(|(_, t)| t).unwrap_or_else(|| "default".into());
    let name = steam::games(&steam::libraries(&roots)).into_iter().find(|g| g.app == app).map(|g| g.name).unwrap_or_else(|| format!("Steam game {app}"));
    if now == tool {
        return Err(format!("{name} is already set to {}: nothing to change", shown(tool)));
    }
    if steam::running() {
        return Err("Close Steam first: it keeps its own copy of this setting while it's open, and would put the old one back.".into());
    }
    Ok(Plan {
        what: format!("{name}: {} → {}", shown(&now), shown(tool)),
        undo: Undo::Tool { tool: "steam_set_proton".into(), args: json!({"app": app, "tool": now, "why": "taking the change back"}) },
    })
}

pub fn steam_set_proton(args: &Value) -> Result<Value, String> {
    let (app, tool) = checked(args)?;
    let root = settings_root()?;
    steam::set_mapping(&root, app, if tool == "default" { None } else { Some(tool) })?;
    // What Steam's file says now, read back (never assumed).
    let after = steam::mapping(&[root]).into_iter().find(|(a, _)| a == app).map(|(_, t)| t).unwrap_or_else(|| "default".into());
    if after != tool {
        return Err(format!("it was written, but Steam's file says {} (not {})", shown(&after), shown(tool)));
    }
    Ok(json!({"app": app, "proton_set_to": shown(&after)}))
}

// ------------------------------------------------------------------ a Steam game's launch options

/// Where Steam keeps one person's own settings for each game (launch options among them).
const LOCAL: [&str; 5] = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"];

/// Steam's per-person settings file: `userdata/<id>/config/localconfig.vdf`. With more than one person on this
/// Steam, the one whose file changed last (who used Steam last). Never an account's name, sign-in or token: only
/// this file's place.
pub(crate) fn local_file() -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in steam::roots() {
        let Ok(dir) = std::fs::read_dir(root.join("userdata")) else { continue };
        for e in dir.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            if id == "0" || !id.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let p = e.path().join("config/localconfig.vdf");
            let Ok(when) = std::fs::metadata(&p).and_then(|m| m.modified()) else { continue };
            if best.as_ref().map(|(t, _)| when > *t).unwrap_or(true) {
                best = Some((when, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Launch options as Steam writes them between quotes (a quote as \", a backslash as \\).
fn as_written(plain: &str) -> String {
    plain.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The same, read the way a person typed them.
fn as_typed(written: &str) -> String {
    let mut out = String::new();
    let mut c = written.chars();
    while let Some(x) = c.next() {
        if x == '\\' {
            match c.next() {
                Some(y @ ('"' | '\\')) => out.push(y),
                Some(y) => {
                    out.push(x);
                    out.push(y);
                }
                None => out.push(x),
            }
        } else {
            out.push(x);
        }
    }
    out
}

/// Could this sit between Steam's quotes as it is? (Every quote escaped, no backslash left hanging at the end.)
fn fits_between_quotes(written: &str) -> bool {
    let mut c = written.chars();
    while let Some(x) = c.next() {
        if x == '"' || (x == '\\' && c.next().is_none()) {
            return false;
        }
    }
    true
}

/// Every game's launch options in this person's Steam, as written in the file: (app, options). Empty when there
/// is no file.
pub(crate) fn launch_options_written() -> Vec<(String, String)> {
    let Some(p) = local_file() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(&p) else { return Vec::new() };
    let n = steam::parse(&text);
    n.get(&LOCAL)
        .map(|apps| apps.entries().iter().filter_map(|(app, g)| g.str(&["LaunchOptions"]).map(|o| (app.clone(), o.to_string()))).collect())
        .unwrap_or_default()
}

/// Every game's launch options as a person would type them.
pub(crate) fn launch_options() -> Vec<(String, String)> {
    launch_options_written().into_iter().map(|(a, o)| (a, as_typed(&o))).collect()
}

/// The app and the new options as Steam writes them. `as_written: true` (how an undo gives the old ones back,
/// character for character) takes them as they are.
fn checked_options(args: &Value) -> Result<(&str, String), String> {
    let app = text(args, "app")?;
    if !app.chars().all(|c| c.is_ascii_digit()) || app.len() > 12 {
        return Err(format!("\"{app}\" isn't a Steam game's id (steam_games lists them)"));
    }
    let given = args.get("options").and_then(Value::as_str).ok_or_else(|| "\"options\" is missing (\"\" clears them)".to_string())?.trim();
    if given.chars().count() > 1000 {
        return Err("those launch options are longer than 1,000 characters".into());
    }
    if given.chars().any(|c| c.is_control()) {
        return Err("launch options are one line: no line breaks or tabs".into());
    }
    let written = if args.get("as_written").and_then(Value::as_bool) == Some(true) {
        if !fits_between_quotes(given) {
            return Err("those launch options aren't written the way Steam's file writes them".into());
        }
        given.to_string()
    } else {
        as_written(given)
    };
    Ok((app, written))
}

fn shown_options(written: &str) -> String {
    if written.is_empty() { "none".into() } else { format!("\u{201c}{}\u{201d}", as_typed(written)) }
}

fn game_name(app: &str) -> String {
    let roots = steam::roots();
    steam::games(&steam::libraries(&roots)).into_iter().find(|g| g.app == app).map(|g| g.name).unwrap_or_else(|| format!("Steam game {app}"))
}

const NO_LOCAL: &str = "Steam has no settings for a person on this PC yet (sign in to Steam once, then close it)";

pub fn steam_set_launch_options_plan(args: &Value) -> Result<Plan, String> {
    let (app, new) = checked_options(args)?;
    if local_file().is_none() {
        return Err(NO_LOCAL.into());
    }
    let now = launch_options_written().into_iter().find(|(a, _)| a == app).map(|(_, o)| o).unwrap_or_default();
    let name = game_name(app);
    if now == new {
        return Err(format!("{name}'s launch options are already {}: nothing to change", shown_options(&new)));
    }
    if steam::running() {
        return Err("Close Steam first: it keeps its own copy of this setting while it's open, and would put the old one back.".into());
    }
    Ok(Plan {
        what: format!("{name}'s launch options: {} → {}", shown_options(&now), shown_options(&new)),
        undo: Undo::Tool { tool: "steam_set_launch_options".into(), args: json!({"app": app, "options": now, "as_written": true, "why": "taking the change back"}) },
    })
}

pub fn steam_set_launch_options(args: &Value) -> Result<Value, String> {
    let (app, new) = checked_options(args)?;
    let p = local_file().ok_or_else(|| NO_LOCAL.to_string())?;
    if steam::running() {
        return Err("Close Steam first: it keeps its own copy of this while it's open.".into());
    }
    // Only this one line changes. If the file can't be read as Steam's, or wouldn't read back the same once
    // written, it's left exactly as it is (never a guess saved over a person's settings).
    let mut bad = false;
    hearth_oss_kit_a::settings_file::update_text(&p, |t| {
        let mut n = steam::parse(t);
        if n.get(&["UserLocalConfigStore"]).is_none() {
            bad = true;
            return t.to_string();
        }
        let game = n.map_mut(&[LOCAL[0], LOCAL[1], LOCAL[2], LOCAL[3], LOCAL[4], app]);
        match game.iter().position(|(k, _)| k.eq_ignore_ascii_case("LaunchOptions")) {
            Some(i) if new.is_empty() => {
                game.remove(i);
            }
            Some(i) => game[i].1 = steam::Node::Str(new.clone()),
            None if new.is_empty() => {}
            None => game.push(("LaunchOptions".into(), steam::Node::Str(new.clone()))),
        }
        let out = steam::write(&n);
        if steam::parse(&out) != n {
            bad = true;
            return t.to_string();
        }
        out
    })
    .map_err(|e| e.to_string())?;
    if bad {
        return Err("Steam's settings file for this person couldn't be read safely, so it wasn't changed.".into());
    }
    // What Steam's file says now, read back (never assumed).
    let after = launch_options_written().into_iter().find(|(a, _)| a == app).map(|(_, o)| o).unwrap_or_default();
    if after != new {
        return Err(format!("it was written, but Steam's file says {} (not {})", shown_options(&after), shown_options(&new)));
    }
    Ok(json!({"app": app, "launch_options": as_typed(&after)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal;
    use crate::tools::{self, gate};

    const CONFIG: &str = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"1245620\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"proton_8\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    /// A home folder with a Steam in it that has Elden Ring set to Proton 8. Tests that use it run one at a time
    /// (the build runs the tests on one thread), since the home folder is the process's own.
    fn fake_home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("hearth-helper-home-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let steam = home.join(".local/share/Steam");
        std::fs::create_dir_all(steam.join("config")).unwrap();
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::write(steam.join("config/config.vdf"), CONFIG).unwrap();
        std::fs::write(steam.join("steamapps/appmanifest_1245620.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"1245620\"\n\t\"name\"\t\t\"ELDEN RING\"\n}\n").unwrap();
        std::fs::create_dir_all(steam.join("userdata/123456/config")).unwrap();
        std::fs::write(steam.join("userdata/123456/config/localconfig.vdf"), LOCALCONFIG).unwrap();
        std::env::set_var("HOME", &home);
        home
    }

    const LOCALCONFIG: &str = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"VoiceReceiveVolume\"\t\t\"0\"\n\t}\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"1245620\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1765000000\"\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"gamemoderun %command%\"\n\t\t\t\t\t}\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-novid -w \\\"1920\\\"\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    fn options_of(app: &str) -> String {
        launch_options().into_iter().find(|(a, _)| a == app).map(|(_, o)| o).unwrap_or_default()
    }

    fn local_text(home: &std::path::Path) -> String {
        std::fs::read_to_string(home.join(".local/share/Steam/userdata/123456/config/localconfig.vdf")).unwrap()
    }

    #[test]
    fn launch_options_are_changed_for_one_game_and_taken_back_exactly() {
        let home = fake_home("launch");
        let before = local_text(&home);
        assert_eq!(options_of("1245620"), "gamemoderun %command%");
        assert_eq!(options_of("730"), "-novid -w \"1920\"", "read the way a person typed them");
        gate::allow_changes(true).unwrap();
        let r = tools::make_change("steam_set_launch_options", &json!({"app": "1245620", "options": "MANGOHUD_CONFIG=\"fps_limit=60\" mangohud %command%", "why": "cap Elden Ring at 60"}), "Claude").unwrap();
        assert_eq!(r["changed"], "ELDEN RING's launch options: \u{201c}gamemoderun %command%\u{201d} → \u{201c}MANGOHUD_CONFIG=\"fps_limit=60\" mangohud %command%\u{201d}");
        assert_eq!(options_of("1245620"), "MANGOHUD_CONFIG=\"fps_limit=60\" mangohud %command%");
        let text = local_text(&home);
        assert!(text.contains("\"LaunchOptions\"\t\t\"MANGOHUD_CONFIG=\\\"fps_limit=60\\\" mangohud %command%\""), "quotes written Steam's way: {text}");
        assert!(text.contains("\"LastPlayed\"\t\t\"1765000000\"") && text.contains("\"VoiceReceiveVolume\"\t\t\"0\""), "nothing else is touched");
        assert_eq!(options_of("730"), "-novid -w \"1920\"", "the other game keeps its own");
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        tools::undo(&list[0].id).unwrap();
        assert_eq!(local_text(&home), before, "taken back: the file is character for character what it was");
    }

    #[test]
    fn launch_options_can_be_cleared_and_given_to_a_game_that_had_none() {
        let home = fake_home("launch-clear");
        let before = local_text(&home);
        gate::allow_changes(true).unwrap();
        tools::make_change("steam_set_launch_options", &json!({"app": "1245620", "options": "", "why": "start it plain"}), "Claude").unwrap();
        assert_eq!(options_of("1245620"), "");
        assert!(!local_text(&home).contains("gamemoderun"));
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list[0].what, "ELDEN RING's launch options: \u{201c}gamemoderun %command%\u{201d} → none");
        tools::undo(&list[0].id).unwrap();
        assert_eq!(steam::parse(&local_text(&home)), steam::parse(&before), "the same settings again");
        // a game Steam has no settings for yet
        tools::make_change("steam_set_launch_options", &json!({"app": "292030", "options": "PROTON_LOG=1 %command%", "why": "log it"}), "Claude").unwrap();
        assert_eq!(options_of("292030"), "PROTON_LOG=1 %command%");
    }

    #[test]
    fn launch_options_that_make_no_sense_are_refused_and_nothing_is_written() {
        let home = fake_home("launch-refuse");
        let before = local_text(&home);
        gate::allow_changes(true).unwrap();
        for (args, has) in [
            (json!({"app": "1245620", "options": "gamemoderun %command%", "why": "x"}), "already"),
            (json!({"app": "1245620", "options": "a\nb", "why": "x"}), "one line"),
            (json!({"app": "elden", "options": "x", "why": "x"}), "isn't a Steam game's id"),
            (json!({"app": "1245620", "why": "x"}), "\"options\" is missing"),
            (json!({"app": "1245620", "options": "x\" \"y", "as_written": true, "why": "x"}), "the way Steam's file writes them"),
        ] {
            let e = tools::make_change("steam_set_launch_options", &args, "Claude").unwrap_err();
            assert!(e.contains(has), "{args}: {e}");
        }
        assert_eq!(local_text(&home), before);
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]));
        // a file that isn't Steam's is never written over
        let p = home.join(".local/share/Steam/userdata/123456/config/localconfig.vdf");
        std::fs::write(&p, "not steam's file").unwrap();
        let e = tools::make_change("steam_set_launch_options", &json!({"app": "1245620", "options": "x %command%", "why": "x"}), "Claude").unwrap_err();
        assert!(e.contains("wasn't changed"), "{e}");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "not steam's file");
    }

    #[test]
    fn with_no_person_on_this_steam_it_says_so() {
        let home = fake_home("launch-nobody");
        std::fs::remove_dir_all(home.join(".local/share/Steam/userdata")).unwrap();
        gate::allow_changes(true).unwrap();
        let e = tools::make_change("steam_set_launch_options", &json!({"app": "1245620", "options": "x %command%", "why": "x"}), "Claude").unwrap_err();
        assert!(e.contains("sign in to Steam once"), "{e}");
    }

    fn set_to() -> String {
        let roots = steam::roots();
        steam::mapping(&roots).into_iter().find(|(a, _)| a == "1245620").map(|(_, t)| t).unwrap_or_else(|| "default".into())
    }

    #[test]
    fn nothing_changes_until_the_person_allows_it() {
        let _home = fake_home("gate");
        assert!(!gate::changes_allowed(), "off until turned on");
        let r = tools::make_change("steam_set_proton", &json!({"app": "1245620", "tool": "proton_10", "why": "Elden Ring won't start"}), "Claude");
        assert_eq!(r.unwrap_err(), gate::HOW_TO_ALLOW);
        assert_eq!(set_to(), "proton_8", "Steam's file is untouched");
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]), "and nothing is in the list");
    }

    #[test]
    fn a_change_is_written_down_first_made_and_can_be_taken_back_exactly() {
        let _home = fake_home("change");
        gate::allow_changes(true).unwrap();
        let plan = steam_set_proton_plan(&json!({"app": "1245620", "tool": "proton_10", "why": "x"})).unwrap();
        assert_eq!(plan.what, "ELDEN RING: proton_8 → proton_10", "the game's name and what it's set to now");
        let r = tools::make_change("steam_set_proton", &json!({"app": "1245620", "tool": "proton_10", "why": "Elden Ring won't start"}), "Claude").unwrap();
        assert_eq!(set_to(), "proton_10");
        assert_eq!(r["changed"], "ELDEN RING: proton_8 → proton_10");
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].asked, "Elden Ring won't start");
        assert_eq!(list[0].ai, "Claude");
        assert!(list[0].can_undo());
        assert_eq!(r["undo_id"], list[0].id.as_str());
        // taken back: exactly what was there
        tools::undo(&list[0].id).unwrap();
        assert_eq!(set_to(), "proton_8");
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert!(!list[0].can_undo(), "it's marked taken back");
        assert!(tools::undo(&list[0].id).unwrap_err().contains("already taken back"));
    }

    #[test]
    fn steams_own_pick_can_be_set_and_taken_back() {
        let _home = fake_home("default");
        gate::allow_changes(true).unwrap();
        tools::make_change("steam_set_proton", &json!({"app": "1245620", "tool": "default", "why": "use Steam's"}), "Ithil").unwrap();
        assert_eq!(set_to(), "default");
        let journal::Listed::Changes(list) = journal::list(&journal::file()) else { panic!("unreadable") };
        assert_eq!(list[0].what, "ELDEN RING: proton_8 → Steam's own pick");
        tools::undo(&list[0].id).unwrap();
        assert_eq!(set_to(), "proton_8");
    }

    #[test]
    fn what_makes_no_sense_is_refused_before_anything_is_written() {
        let _home = fake_home("refuse");
        gate::allow_changes(true).unwrap();
        for (args, has) in [
            (json!({"app": "1245620", "tool": "proton_8", "why": "x"}), "already set"),
            (json!({"app": "elden", "tool": "proton_10", "why": "x"}), "isn't a Steam game's id"),
            (json!({"app": "1245620", "tool": "proton 10; rm -rf ~", "why": "x"}), "isn't a Proton's name"),
            (json!({"app": "1245620", "why": "x"}), "\"tool\" is missing"),
        ] {
            let e = tools::make_change("steam_set_proton", &args, "Claude").unwrap_err();
            assert!(e.contains(has), "{args}: {e}");
        }
        assert_eq!(set_to(), "proton_8");
        assert_eq!(journal::list(&journal::file()), journal::Listed::Changes(vec![]), "a refused change isn't in the list");
        assert!(tools::make_change("pc_facts", &json!({}), "Claude").unwrap_err().contains("only looks"));
    }
}
