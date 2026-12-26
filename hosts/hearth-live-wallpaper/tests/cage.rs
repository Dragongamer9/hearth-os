//! The box, tried for real: what a program inside it can see and reach. In CI it must run (HLW_NEEDS_BOX=1).
use hearth_live_wallpaper::sandbox::{Cage, args, works};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;

#[test]
fn nothing_gets_out_of_the_box() {
    if !works() { assert!(std::env::var_os("HLW_NEEDS_BOX").is_none(), "bubblewrap doesn't work here"); eprintln!("skipped: no bubblewrap here"); return; }
    let d = std::env::temp_dir().canonicalize().unwrap().join(format!("hlw-cage-{}", std::process::id()));
    let (home, run) = (d.join("home"), d.join("run"));
    let (wall, cache) = (home.join("Steam/steamapps/workshop/content/431960/1"), home.join(".cache/box"));
    for p in [&wall, &cache, &run, &home.join("Steam/config"), &home.join(".ssh")] { std::fs::create_dir_all(p).unwrap(); }
    std::fs::write(home.join("Steam/config/loginusers.vdf"), "secret").unwrap();
    std::fs::write(home.join(".ssh/id"), "secret").unwrap();
    std::fs::write(wall.join("project.json"), "mine").unwrap();
    std::fs::write(run.join("bus"), "").unwrap();
    // a server on this PC, as a router or another program would be
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    server.set_nonblocking(true).unwrap();
    let sh = PathBuf::from("/bin/bash").canonicalize().unwrap();
    let go = |network: bool, script: &str| {
        let c = Cage { home: &home, runtime: &run, program: &sh, read: vec![wall.clone()], cache: &cache, network, wayland: None };
        let o = Command::new("bwrap").args(args(&c)).arg(&sh).args(["-c", script]).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).trim().to_string(), String::from_utf8_lossy(&o.stderr).trim().to_string())
    };
    let w = wall.display();
    assert_eq!(go(false, &format!("cat {w}/project.json")).0, "mine");
    assert_eq!(go(false, &format!("find {} -type f", home.display())).0, format!("{w}/project.json"), "the wallpaper is all there is in the home folder");
    assert_eq!(go(false, &format!("ls -A {}", run.display())).0, "", "not the session's bus");
    let _ = go(false, &format!("echo x > {w}/project.json; echo x > {w}/new; rm -f {w}/project.json"));
    assert_eq!(std::fs::read_to_string(wall.join("project.json")).unwrap(), "mine");
    assert!(!wall.join("new").exists());
    assert_eq!(go(false, "echo $DBUS_SESSION_BUS_ADDRESS$SSH_AUTH_SOCK").0, "");
    let _ = go(false, &format!("echo kept > {}/kept", cache.display()));
    assert_eq!(std::fs::read_to_string(cache.join("kept")).unwrap().trim(), "kept");
    let reach = format!("exec 3<>/dev/tcp/127.0.0.1/{port} && echo hello >&3 && echo reached");
    assert_eq!(go(false, &reach).0, "", "no network");
    assert!(server.accept().is_err());
    assert_eq!(go(true, &reach).0, "reached", "and the test itself would have seen it");
    let (mut c, _) = server.accept().unwrap();
    let mut s = String::new();
    c.set_nonblocking(false).unwrap();
    let _ = c.read_to_string(&mut s);
    assert_eq!(s.trim(), "hello");
    let _ = std::io::stdout().flush();
    let _ = std::fs::remove_dir_all(d);
}
