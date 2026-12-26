//! The box every player runs in: bubblewrap, with no network, a home folder that's empty but for this wallpaper (read
//! only) and its own cache, no session bus, and the rest of the PC read only. A wallpaper is somebody else's work: a
//! web page in it is somebody else's code. WebKit puts its own, tighter box inside this one for the page itself.
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub struct Cage<'a> {
    pub home: &'a Path,
    pub runtime: &'a Path,
    /// This program (it can be the Store's copy in the home folder).
    pub program: &'a Path,
    /// What it may read: the wallpaper's folder or file, Wallpaper Engine's assets.
    pub read: Vec<PathBuf>,
    /// The only place it can write.
    pub cache: &'a Path,
    pub network: bool,
    pub wayland: Option<String>,
}
/// bwrap's arguments, up to the program's own.
pub fn args(b: &Cage) -> Vec<OsString> {
    let mut a: Vec<OsString> = Vec::new();
    let mut put = |v: &[&std::ffi::OsStr]| a.extend(v.iter().map(|s| s.to_os_string()));
    let s = |s: &'static str| std::ffi::OsStr::new(s);
    put(&[s("--die-with-parent"), s("--new-session"), s("--ro-bind"), s("/"), s("/"), s("--dev-bind"), s("/dev"), s("/dev"), s("--dev-bind"), s("/proc"), s("/proc")]);
    put(&[s("--tmpfs"), s("/tmp"), s("--tmpfs"), b.home.as_os_str(), s("--tmpfs"), b.runtime.as_os_str()]);
    if !b.network { put(&[s("--unshare-net")]); }
    for f in [".local/share/fonts", ".fonts", ".config/fontconfig"] { let p = b.home.join(f); put(&[s("--ro-bind-try"), p.as_os_str(), p.as_os_str()]); }
    // The screen and the sound, by name: nothing else of the session (not its bus, not Hearth's own sockets).
    let display = b.wayland.clone().unwrap_or_else(|| "wayland-0".into());
    for f in [display.as_str(), "pulse/native", "pipewire-0"] {
        let p = b.runtime.join(f);   // (an absolute WAYLAND_DISPLAY replaces the folder)
        put(&[s("--ro-bind-try"), p.as_os_str(), p.as_os_str()]);
    }
    for p in b.read.iter().map(PathBuf::as_path).chain([b.program]) { put(&[s("--ro-bind"), p.as_os_str(), p.as_os_str()]); }
    put(&[s("--bind"), b.cache.as_os_str(), b.cache.as_os_str()]);
    for (k, v) in [("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data"), ("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "state")] {
        let p = b.cache.join(v);
        put(&[s("--setenv"), s(k), p.as_os_str()]);
    }
    for k in ["DBUS_SESSION_BUS_ADDRESS", "SSH_AUTH_SOCK", "GPG_AGENT_INFO", "http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "all_proxy",
              "FRAME_ALLOW_UNSANDBOXED_WEB", "WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", "STEAM_PATH", "FRAME_WE_ASSETS", "FRAME_MPV_DLL"] { put(&[s("--unsetenv"), s(k)]); }
    // Not KDE (its way of placing a wallpaper), whatever the session says; GTK on Wayland.
    put(&[s("--setenv"), s("XDG_CURRENT_DESKTOP"), s("wlroots"), s("--setenv"), s("GDK_BACKEND"), s("wayland"), s("--chdir"), s("/"), s("--")]);
    a
}
/// Whether the box can be made on this PC, tried once.
pub fn works() -> bool {
    static WORKS: OnceLock<bool> = OnceLock::new();
    *WORKS.get_or_init(|| Command::new("bwrap").args(["--unshare-net", "--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev", "--tmpfs", "/tmp", "true"])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(network: bool) -> Vec<String> {
        let b = Cage { home: Path::new("/home/u"), runtime: Path::new("/run/user/1000"), program: Path::new("/home/u/.local/bin/hlw"),
            read: vec!["/home/u/.local/share/Steam/steamapps/workshop/content/431960/7".into()], cache: Path::new("/home/u/.cache/hlw/box/a"), network, wayland: Some("wayland-1".into()) };
        args(&b).into_iter().map(|s| s.into_string().unwrap()).collect()
    }
    #[test]
    fn no_network_no_home_and_no_session_bus() {
        let l = line(false);
        assert!(l.contains(&"--unshare-net".into()));
        assert!(!line(true).contains(&"--unshare-net".into()), "only when the person allowed it");
        let at = |w: &str| l.iter().position(|x| x == w).unwrap_or_else(|| panic!("{w} missing"));
        // the home folder is emptied before the wallpaper is put back, or it would show everything
        assert_eq!(l[at("/home/u") - 1], "--tmpfs");
        let w = at("/home/u/.local/share/Steam/steamapps/workshop/content/431960/7");
        assert!(at("/home/u") < w && l[w - 1] == "--ro-bind", "the wallpaper can be read, not changed");
        assert!(!l.iter().any(|x| x.ends_with("/bus") || x == "/home/u/.local/share/Steam"));
        let writable: Vec<_> = l.windows(2).filter(|p| p[0] == "--bind").map(|p| p[1].clone()).collect();
        assert_eq!(writable, ["/home/u/.cache/hlw/box/a"]);
        assert!(l.windows(2).any(|p| p == ["--unsetenv", "FRAME_ALLOW_UNSANDBOXED_WEB"]));
    }
}
