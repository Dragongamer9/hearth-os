//! Chromium draws its own title bar unless a profile says to use the system one, and
//! nothing outside the profile can set that. So the setting is added to each profile
//! that has never had it. One that has it keeps its value, which is how someone turns
//! Chromium's own title bar back on.

use std::{
    collections::HashSet,
    fs::{self, Permissions},
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde_json::{Map, Value, json};

use crate::{data_home, home, write_atomic};

const CHECK_EVERY: Duration = Duration::from_secs(10);
const CHROMIUM: &str = "org.chromium.Chromium";

pub fn watch() {
    let installations = [PathBuf::from("/var/lib/flatpak/app"), data_home().join("flatpak/app")];
    let data = home().join(".var/app").join(CHROMIUM).join("config/chromium");
    let mut done = HashSet::new();
    loop {
        if installations.iter().any(|root| root.join(CHROMIUM).exists()) {
            update_browser(&data, &mut done);
        }
        thread::sleep(CHECK_EVERY);
    }
}

fn update_browser(data: &Path, done: &mut HashSet<PathBuf>) {
    // A running browser would write over the change when it closes.
    if data.join("SingletonLock").symlink_metadata().is_ok() {
        return;
    }
    let mut profiles: Vec<PathBuf> = fs::read_dir(data)
        .map(|dir| dir.flatten().map(|entry| entry.path()).filter(|path| path.join("Preferences").is_file()).collect())
        .unwrap_or_default();
    // Chromium that hasn't run yet gets its first profile from us.
    if !profiles.iter().any(|path| path.ends_with("Default")) {
        profiles.push(data.join("Default"));
    }
    for profile in profiles {
        if !done.contains(&profile) {
            match update_profile(&profile) {
                Ok(()) => { done.insert(profile); }
                Err(error) => eprintln!("lumen-gtk-theme: {}: {error}", profile.display()),
            }
        }
    }
}

fn update_profile(profile: &Path) -> io::Result<()> {
    let path = profile.join("Preferences");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(profile)?;
            "{}".to_owned()
        }
        Err(error) => return Err(error),
    };
    let Some(updated) = with_system_title_bar(&text)? else { return Ok(()) };
    write_atomic(&path, &updated)?;
    fs::set_permissions(&path, Permissions::from_mode(0o600))
}

/// The preferences with the setting added, or `None` if they already have one.
fn with_system_title_bar(text: &str) -> io::Result<Option<String>> {
    let mut preferences: Map<String, Value> = serde_json::from_str(text)?;
    let browser = preferences.entry("browser").or_insert_with(|| json!({}));
    let Some(browser) = browser.as_object_mut() else { return Ok(None) };
    if browser.contains_key("custom_chrome_frame") {
        return Ok(None);
    }
    browser.insert("custom_chrome_frame".to_owned(), Value::Bool(false));
    Ok(Some(serde_json::to_string(&preferences)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumen-browsers-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn frame(profile: &Path) -> Value {
        let text = fs::read_to_string(profile.join("Preferences")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["browser"]["custom_chrome_frame"].clone()
    }

    #[test]
    fn adds_the_setting_and_keeps_everything_else() {
        let updated = with_system_title_bar(r#"{"a":1,"browser":{"b":2}}"#).unwrap().unwrap();
        let value: Value = serde_json::from_str(&updated).unwrap();
        assert_eq!(value, json!({"a":1,"browser":{"b":2,"custom_chrome_frame":false}}));
    }

    #[test]
    fn keeps_a_choice_already_made() {
        assert_eq!(with_system_title_bar(r#"{"browser":{"custom_chrome_frame":true}}"#).unwrap(), None);
    }

    #[test]
    fn leaves_damaged_preferences_alone() {
        assert!(with_system_title_bar("{not json").is_err());
    }

    #[test]
    fn creates_a_first_profile() {
        let dir = folder("create");
        update_browser(&dir, &mut HashSet::new());
        assert_eq!(frame(&dir.join("Default")), json!(false));
    }

    #[test]
    fn updates_every_profile_but_never_a_running_browser() {
        let dir = folder("profiles");
        let second = dir.join("Profile 1");
        fs::create_dir_all(&second).unwrap();
        fs::write(second.join("Preferences"), "{}").unwrap();
        std::os::unix::fs::symlink("host-1", dir.join("SingletonLock")).unwrap();
        update_browser(&dir, &mut HashSet::new());
        assert_eq!(fs::read_to_string(second.join("Preferences")).unwrap(), "{}");
        fs::remove_file(dir.join("SingletonLock")).unwrap();
        update_browser(&dir, &mut HashSet::new());
        assert_eq!(frame(&second), json!(false));
        assert_eq!(fs::metadata(second.join("Preferences")).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
