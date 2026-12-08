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
        std::env::set_var("HOME", &home);
        home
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
