//! Keeps GTK and libadwaita apps matching Lumen. Watches the palette Lumen exports
//! and applies its dark or light mode and accent colour to the GTK settings and
//! stylesheets, so open apps change along with the desktop.
//!
//! GTK 3 reads gtk.css once, when an app starts, but rereads its theme whenever the
//! theme name changes. So its colours live in a user copy of the theme, not gtk.css,
//! where they would outrank every later change for as long as the app stays open.

mod browsers;

use std::{
    env, ffi::CString, fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

use serde_json::Value;

/// Lumen draws the title bar of GTK 4 windows, so they drop their own buttons, corners and shadow.
const GTK4_CSS: &str = "\
:root { --window-radius: 0; }
window.csd, window.csd:backdrop { border-radius: 0; box-shadow: none; outline: none; }
windowcontrols, windowcontrols.start:not(.empty), windowcontrols.end:not(.empty) {
  min-width: 0; min-height: 0; margin: 0; padding: 0; border-spacing: 0;
}
windowcontrols button, windowcontrols button image {
  min-width: 0; min-height: 0; margin: 0; padding: 0; border: none; outline: none;
  background: none; box-shadow: none; opacity: 0; -gtk-icon-size: 0;
}
";
/// Only used if the kernel can't report file changes.
const POLL: Duration = Duration::from_secs(1);
const IMPORT: &str = "@import url(\"lumen.css\");";
/// How long each GTK 3 theme name stays set, so that apps see both.
const THEME_FLIP: Duration = Duration::from_millis(150);
const GTK3_THEMES: [&str; 2] = ["adw-gtk3", "adw-gtk3-dark"];
/// The accent choices libadwaita offers through GSettings.
const ACCENTS: [(&str, (u8, u8, u8)); 9] = [
    ("blue", (0x35, 0x84, 0xe4)),
    ("teal", (0x21, 0x90, 0xa4)),
    ("green", (0x3a, 0x94, 0x4a)),
    ("yellow", (0xc8, 0x88, 0x00)),
    ("orange", (0xed, 0x5b, 0x00)),
    ("red", (0xe6, 0x2d, 0x42)),
    ("pink", (0xd5, 0x61, 0x99)),
    ("purple", (0x91, 0x41, 0xac)),
    ("slate", (0x6f, 0x83, 0x96)),
];

#[derive(Debug, PartialEq)]
struct Theme {
    dark: bool,
    accent: String,
    on_accent: String,
    surface: String,
    surface_low: String,
    surface_container: String,
    surface_high: String,
    text: String,
}

impl Theme {
    fn parse(json: &str) -> Option<Theme> {
        let value: Value = serde_json::from_str(json).ok()?;
        let color = |key: &str| value.get(key)?.as_str().filter(|c| is_hex_color(c)).map(str::to_owned);
        Some(Theme {
            dark: value.get("dark")?.as_bool()?,
            accent: color("primary_container").or_else(|| color("primary"))?,
            on_accent: color("on_primary_container").or_else(|| color("on_primary"))?,
            surface: color("surface")?,
            surface_low: color("surface_container_low")?,
            surface_container: color("surface_container")?,
            surface_high: color("surface_container_high")?,
            text: color("on_surface")?,
        })
    }

    fn roles(&self) -> [(&'static str, &str); 21] {
        let roles = [
            ("accent-bg", self.accent.as_str()),
            ("accent-fg", self.on_accent.as_str()),
            ("accent", self.accent.as_str()),
            ("window-bg", self.surface.as_str()),
            ("window-fg", self.text.as_str()),
            ("view-bg", self.surface.as_str()),
            ("view-fg", self.text.as_str()),
            ("headerbar-bg", self.surface.as_str()),
            ("headerbar-fg", self.text.as_str()),
            ("headerbar-backdrop", self.surface.as_str()),
            ("sidebar-bg", self.surface_low.as_str()),
            ("sidebar-fg", self.text.as_str()),
            ("sidebar-backdrop", self.surface_low.as_str()),
            ("secondary-sidebar-bg", self.surface_low.as_str()),
            ("secondary-sidebar-fg", self.text.as_str()),
            ("card-bg", self.surface_container.as_str()),
            ("card-fg", self.text.as_str()),
            ("popover-bg", self.surface_high.as_str()),
            ("popover-fg", self.text.as_str()),
            ("dialog-bg", self.surface_high.as_str()),
            ("dialog-fg", self.text.as_str()),
        ];
        roles
    }

    /// Older GTK and libadwaita use named colours.
    fn named_colors(&self) -> String {
        let mut css = String::from("/* Written by lumen-gtk-theme. Changes here are replaced. */\n");
        for (role, color) in self.roles() {
            css += &format!("@define-color {}_color {color};\n", role.replace('-', "_"));
        }
        css
    }

    /// Newer libadwaita uses variables.
    fn gtk4_css(&self) -> String {
        let mut css = self.named_colors() + ":root {\n";
        for (role, color) in self.roles() {
            css += &format!("  --{role}-color: {color};\n");
        }
        css + "}\n" + GTK4_CSS
    }

    /// The installed theme for this mode with our colours on top.
    fn gtk3_css(&self) -> String {
        format!(
            "@import url(\"file:///usr/share/themes/{}/gtk-3.0/gtk.css\");\n{}",
            gtk3_theme(self),
            self.named_colors(),
        )
    }

    fn accent_name(&self) -> &'static str {
        let Some((r, g, b)) = rgb(&self.accent) else { return "blue" };
        ACCENTS
            .iter()
            .min_by_key(|(_, (ar, ag, ab))| {
                let d = |x: u8, y: u8| (i32::from(x) - i32::from(y)).pow(2);
                d(r, *ar) + d(g, *ag) + d(b, *ab)
            })
            .map_or("blue", |(name, _)| name)
    }
}

fn is_hex_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn rgb(color: &str) -> Option<(u8, u8, u8)> {
    let part = |range| u8::from_str_radix(color.get(range)?, 16).ok();
    Some((part(1..3)?, part(3..5)?, part(5..7)?))
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

fn colors_path() -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
        .join("lumen/colors.json")
}

fn config_home() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}

fn data_home() -> PathBuf {
    env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"))
}

fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&temp, contents)?;
    fs::rename(temp, path)
}

/// Adds our import to the top of gtk.css, keeping anything the user wrote there.
fn with_import(existing: &str) -> Option<String> {
    (!existing.lines().any(|line| line.trim() == IMPORT)).then(|| format!("{IMPORT}\n{existing}"))
}

fn write_gtk_files(config: &Path, data: &Path, theme: &Theme) -> io::Result<()> {
    let settings = format!(
        "[Settings]\ngtk-application-prefer-dark-theme={}\ngtk-theme-name={}\n",
        theme.dark,
        gtk3_theme(theme),
    );
    for version in ["gtk-3.0", "gtk-4.0"] {
        let dir = config.join(version);
        fs::create_dir_all(&dir)?;
        // Replacing the old file also clears colours written by earlier versions.
        let css = if version == "gtk-4.0" { theme.gtk4_css() } else { "/* See the adw-gtk3 theme in the user data folder. */\n".to_owned() };
        write_atomic(&dir.join("lumen.css"), &css)?;
        let gtk_css = dir.join("gtk.css");
        let existing = fs::read_to_string(&gtk_css).unwrap_or_default();
        if let Some(updated) = with_import(&existing) {
            write_atomic(&gtk_css, &updated)?;
        }
        let ini = dir.join("settings.ini");
        // A settings.ini the user wrote stays theirs.
        let ours = fs::read_to_string(&ini).map_or(true, |text| text.contains("gtk-application-prefer-dark-theme") && text.lines().count() == 3);
        if ours {
            write_atomic(&ini, &settings)?;
        }
    }
    // Both names get the current colours, so the flip that makes apps reload never
    // shows the other mode.
    for name in GTK3_THEMES {
        let dir = data.join("themes").join(name).join("gtk-3.0");
        fs::create_dir_all(&dir)?;
        write_atomic(&dir.join("gtk.css"), &theme.gtk3_css())?;
    }
    Ok(())
}

fn gtk3_theme(theme: &Theme) -> &'static str {
    if theme.dark { "adw-gtk3-dark" } else { "adw-gtk3" }
}

fn gsettings(key: &str, value: &str) {
    let result = Command::new("gsettings").args(["set", "org.gnome.desktop.interface", key, value]).status();
    if !matches!(result, Ok(status) if status.success()) {
        eprintln!("lumen-gtk-theme: couldn't set {key}");
    }
}

/// The colour-scheme values to set, in order. Open GTK 4 apps reread gtk.css only
/// when dark mode flips, so a new palette in the same mode flips there and straight
/// back. Sent with no gap, apps restyle with the new colours and never draw the
/// opposite mode.
fn scheme_changes(previous: Option<&Theme>, theme: &Theme) -> Vec<&'static str> {
    let (wanted, opposite) = if theme.dark { ("prefer-dark", "prefer-light") } else { ("prefer-light", "prefer-dark") };
    match previous {
        Some(previous) if previous.dark == theme.dark => vec![opposite, wanted],
        _ => vec![wanted],
    }
}

/// The GTK 3 theme names to set, in order. A new palette in the same mode has to
/// change the name and change it back for open apps to load it.
fn gtk3_theme_changes(previous: Option<&Theme>, theme: &Theme) -> Vec<&'static str> {
    let wanted = gtk3_theme(theme);
    match previous {
        Some(previous) if previous.dark == theme.dark => {
            vec![if theme.dark { "adw-gtk3" } else { "adw-gtk3-dark" }, wanted]
        }
        _ => vec![wanted],
    }
}

fn apply(previous: Option<&Theme>, theme: &Theme) {
    if let Err(error) = write_gtk_files(&config_home(), &data_home(), theme) {
        eprintln!("lumen-gtk-theme: couldn't write GTK files: {error}");
    }
    // Open apps restyle from this one, so it goes straight after the stylesheets.
    for scheme in scheme_changes(previous, theme) {
        gsettings("color-scheme", scheme);
    }
    if previous.is_none_or(|previous| previous.accent_name() != theme.accent_name()) {
        gsettings("accent-color", theme.accent_name());
    }
    for (i, name) in gtk3_theme_changes(previous, theme).into_iter().enumerate() {
        if i > 0 {
            thread::sleep(THEME_FLIP);
        }
        gsettings("gtk-theme", name);
    }
}

/// Reports when a file in a folder finishes being written, so a change applies at
/// once and is never read half written.
struct DirWatch(libc::c_int);

impl DirWatch {
    fn new(dir: &Path) -> io::Result<DirWatch> {
        fs::create_dir_all(dir)?;
        let path = CString::new(dir.as_os_str().as_bytes())?;
        // SAFETY: `path` is a valid C string for the duration of the call.
        unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::inotify_add_watch(fd, path.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) < 0 {
                let error = io::Error::last_os_error();
                libc::close(fd);
                return Err(error);
            }
            Ok(DirWatch(fd))
        }
    }

    /// Blocks until something changes.
    fn wait(&self) -> io::Result<()> {
        let mut events = [0u8; 4096];
        // SAFETY: the buffer is valid for writes of its full length.
        let read = unsafe { libc::read(self.0, events.as_mut_ptr().cast(), events.len()) };
        if read < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

fn main() {
    thread::spawn(browsers::watch);
    let path = colors_path();
    let watch = path.parent().and_then(|dir| {
        DirWatch::new(dir).inspect_err(|error| eprintln!("lumen-gtk-theme: polling instead of watching: {error}")).ok()
    });
    let mut applied = None;
    loop {
        let theme = fs::read_to_string(&path).ok().and_then(|text| Theme::parse(&text));
        if let Some(theme) = theme.filter(|theme| applied.as_ref() != Some(theme)) {
            apply(applied.as_ref(), &theme);
            applied = Some(theme);
        }
        if !watch.as_ref().is_some_and(|watch| watch.wait().is_ok()) {
            thread::sleep(POLL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLORS: &str = r##"{
      "dark": true, "primary": "#0078d7", "on_primary": "#ffffff",
      "primary_container": "#0078d7", "on_primary_container": "#ffffff",
      "surface": "#1e1e1e", "surface_container_low": "#191919", "surface_container": "#262626",
      "surface_container_high": "#2b2b2b", "on_surface": "#ffffff"
    }"##;

    fn theme() -> Theme {
        Theme::parse(COLORS).unwrap()
    }

    #[test]
    fn open_apps_reload_for_every_palette_change() {
        let dark = theme();
        let light = Theme { dark: false, ..theme() };
        // Nothing to reload at startup, and a real mode change reloads by itself.
        assert_eq!(scheme_changes(None, &dark), ["prefer-dark"]);
        assert_eq!(scheme_changes(Some(&light), &dark), ["prefer-dark"]);
        assert_eq!(scheme_changes(Some(&dark), &light), ["prefer-light"]);
        // A new accent in the same mode needs the flip, and must end in that mode.
        let accent = Theme { accent: "#e81123".into(), ..theme() };
        assert_eq!(scheme_changes(Some(&dark), &accent), ["prefer-light", "prefer-dark"]);
        let light_accent = Theme { dark: false, accent: "#e81123".into(), ..theme() };
        assert_eq!(scheme_changes(Some(&light), &light_accent), ["prefer-dark", "prefer-light"]);
    }

    #[test]
    fn watching_reports_a_finished_write() {
        let dir = env::temp_dir().join(format!("lumen-gtk-theme-watch-{}", std::process::id()));
        let watch = DirWatch::new(&dir).unwrap();
        fs::write(dir.join("colors.json"), "{}").unwrap();
        watch.wait().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_lumen_palette() {
        let theme = theme();
        assert!(theme.dark);
        assert_eq!(theme.surface, "#1e1e1e");
        assert_eq!(theme.accent, "#0078d7");
    }

    #[test]
    fn rejects_incomplete_or_unsafe_palettes() {
        assert_eq!(Theme::parse("{}"), None);
        assert_eq!(Theme::parse("not json"), None);
        let injected = COLORS.replace("#1e1e1e", "red;} * {color:red");
        assert_eq!(Theme::parse(&injected), None);
    }

    #[test]
    fn css_covers_both_gtk_styles() {
        let css = theme().gtk4_css();
        assert!(css.contains("@define-color window_bg_color #1e1e1e;"));
        assert!(css.contains("--window-bg-color: #1e1e1e;"));
        assert!(css.contains("@define-color accent_bg_color #0078d7;"));
    }

    #[test]
    fn picks_nearest_adwaita_accent() {
        let mut theme = theme();
        assert_eq!(theme.accent_name(), "blue");
        theme.accent = "#e81123".into();
        assert_eq!(theme.accent_name(), "red");
        theme.accent = "#00b294".into();
        assert_eq!(theme.accent_name(), "teal");
    }

    #[test]
    fn open_gtk3_apps_reload_for_every_palette_change() {
        let dark = theme();
        let light = Theme { dark: false, ..theme() };
        assert_eq!(gtk3_theme_changes(None, &dark), ["adw-gtk3-dark"]);
        assert_eq!(gtk3_theme_changes(Some(&light), &dark), ["adw-gtk3-dark"]);
        let accent = Theme { accent: "#e81123".into(), ..theme() };
        assert_eq!(gtk3_theme_changes(Some(&dark), &accent), ["adw-gtk3", "adw-gtk3-dark"]);
    }

    #[test]
    fn import_is_added_once_and_keeps_user_css() {
        let added = with_import("window { margin: 1px; }\n").unwrap();
        assert!(added.starts_with(IMPORT));
        assert!(added.contains("margin: 1px"));
        assert_eq!(with_import(&added), None);
    }

    #[test]
    fn writes_files_and_keeps_user_settings() {
        let dir = env::temp_dir().join(format!("lumen-gtk-theme-test-{}", std::process::id()));
        let gtk3 = dir.join("gtk-3.0");
        fs::create_dir_all(&gtk3).unwrap();
        fs::write(gtk3.join("settings.ini"), "[Settings]\ngtk-font-name=Mine\n").unwrap();
        fs::write(gtk3.join("gtk.css"), "/* mine */\n").unwrap();

        write_gtk_files(&dir, &dir, &theme()).unwrap();

        assert_eq!(fs::read_to_string(gtk3.join("settings.ini")).unwrap(), "[Settings]\ngtk-font-name=Mine\n");
        assert!(fs::read_to_string(gtk3.join("gtk.css")).unwrap().contains("/* mine */"));
        assert!(fs::read_to_string(dir.join("gtk-4.0/lumen.css")).unwrap().contains("#1e1e1e"));
        assert!(fs::read_to_string(dir.join("gtk-4.0/settings.ini")).unwrap().contains("adw-gtk3-dark"));
        // GTK 3 colours must stay out of gtk.css, which open apps never reread.
        assert!(!fs::read_to_string(gtk3.join("lumen.css")).unwrap().contains("#1e1e1e"));
        for name in GTK3_THEMES {
            let css = fs::read_to_string(dir.join("themes").join(name).join("gtk-3.0/gtk.css")).unwrap();
            assert!(css.starts_with("@import url(\"file:///usr/share/themes/adw-gtk3-dark/"));
            assert!(css.contains("#1e1e1e"));
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
