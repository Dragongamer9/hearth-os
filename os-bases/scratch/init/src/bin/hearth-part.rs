//! hearth-part: starts an app's newer copy from the Hearth Store, or the one built into Hearth (src/parts.rs). The same
//! commands as the Debian edition's:
//!
//!   hearth-part path ID BUILT-IN | run ID BUILT-IN [ARGS] | failed ID | ok ID | retry ID | remove ID | status [ID]
//!   hearth-part install ID VERSION URL SHA256 OS INNER-PATH
//!   hearth-part previous ID        (new here) back to the version before this one

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{exit, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use hearth_init::parts::Parts;
use hearth_init::update;

static CHILD: AtomicI32 = AtomicI32::new(0);

extern "C" fn pass_on(sig: libc::c_int) {
    let pid = CHILD.load(Ordering::SeqCst);
    if pid > 0 {
        unsafe { libc::kill(pid, sig) };
    }
}

fn notify(text: &str) {
    let _ = Command::new("notify-send").args(["-a", "Hearth Store", "Hearth Store", text]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn built_in(program: &str, args: &[String]) -> ! {
    let e = Command::new(program).args(args).exec();
    eprintln!("hearth-part: couldn't start {program}: {e}");
    exit(127)
}

fn run(p: &Parts, id: &str, builtin: &str, args: &[String]) -> ! {
    let mut program = p.chosen(id, builtin);
    if program == builtin && !Path::new(builtin).exists() && !p.is_root {
        // Its icon or its service is here and the app isn't (they came along from the system before): it's got, as its person had it.
        match again(p, id) {
            Ok(()) => program = p.chosen(id, builtin),
            Err(e) => eprintln!("hearth-part: {id} isn't here, and couldn't be got from the Store: {e}"),
        }
    }
    if program == builtin {
        built_in(builtin, args);
    }
    let quick = Duration::from_secs_f64(std::env::var("HEARTH_PART_QUICK").ok().and_then(|v| v.parse().ok()).unwrap_or(15.0));
    let begun = Instant::now();
    let Ok(mut child) = Command::new(&program).args(args).spawn() else {
        // it can't even be started (made for another processor, a library missing)
        if let Some(t) = p.failed(id) {
            notify(&t);
        }
        built_in(builtin, args);
    };
    CHILD.store(child.id() as i32, Ordering::SeqCst);
    let stops = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];
    for s in stops {
        unsafe { libc::signal(s, pass_on as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
    let status = loop {
        match child.wait() {
            Ok(s) => break s,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => exit(1),
        }
    };
    let asked = status.signal().is_some_and(|s| stops.contains(&s)) || status.code() == Some(143);
    // (with nothing built in to go back to, its own answer is the answer: asked for something it doesn't know, it ends at once, and isn't broken)
    if !status.success() && begun.elapsed() < quick && !asked && Path::new(builtin).exists() {
        if let Some(t) = p.failed(id) {
            notify(&t);
        }
        built_in(builtin, args);
    }
    if begun.elapsed() >= quick {
        p.ok(id);
    }
    exit(status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0)))
}

fn install(p: &Parts, a: &[&str]) -> Result<(), String> {
    let [id, version, url, sha, os, inner] = a else { return Err("install ID VERSION URL SHA256 OS INNER-PATH".into()) };
    if !url.starts_with("https://") {
        return Err("only https downloads".into());
    }
    std::fs::create_dir_all(&p.root).map_err(|e| e.to_string())?;
    let tmp = p.root.join(format!(".download-{}.tar.gz", std::process::id()));
    let ok = Command::new("curl").args(["-fsSL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "-o"]).arg(&tmp).arg(url).status().is_ok_and(|s| s.success());
    let r = if ok { p.install(id, version, &tmp, url, sha, os, inner) } else { Err("the download didn't work: check the internet connection and try again".into()) };
    let _ = std::fs::remove_file(&tmp);
    r
}

/// Said at most once in ten minutes for each app: a service asks again and again.
fn notify_now_and_then(p: &Parts, id: &str, text: &str) {
    let mark = p.run.join(format!("hearth-part-{id}.said"));
    if std::fs::metadata(&mark).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(600))) {
        return;
    }
    let _ = std::fs::create_dir_all(&p.run).and_then(|()| std::fs::write(&mark, ""));
    notify(text);
}

const LIST: &str = "https://hearthos.fun/store/catalog.json";
const NO_INTERNET: &str = "there's no internet, or the Store doesn't answer";

/// The Store's list, when it's signed by its owner.
fn store_list() -> Result<serde_json::Value, String> {
    let get = |url: &str| Command::new("curl").args(["-fsSL", "--proto", "=https", "--retry", "2", "--connect-timeout", "10", "--max-time", "60", url]).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout);
    let (text, sig) = (get(LIST).ok_or(NO_INTERNET)?, get(&format!("{LIST}.sig")).ok_or(NO_INTERNET)?);
    let key = std::fs::read_to_string(update::KEY).ok().and_then(|t| update::read_key(&t)).ok_or("there's no key here to check the Store's list with")?;
    if !update::signed(&key, &text, &String::from_utf8_lossy(&sig)) {
        return Err("the Store's list isn't signed as it should be".into());
    }
    serde_json::from_slice(&text).map_err(|_| "the Store's list can't be read".into())
}

/// Gets an app that isn't here. Pressed twice, the second waits for the first.
fn again(p: &Parts, id: &str) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let e2s = |e: std::io::Error| e.to_string();
    if !hearth_init::parts::safe(id) {
        return Err("a bad name".into());
    }
    std::fs::create_dir_all(&p.root).map_err(e2s)?;
    let lock = std::fs::File::create(p.root.join(format!(".again-{id}"))).map_err(e2s)?;
    unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) };
    if p.info(id).is_some() {
        return Ok(());
    }
    let r = store_list().and_then(|l| p.offered(&l, id).ok_or_else(|| "the Store doesn't have it for this system".to_string())).and_then(|(name, part)| {
        notify_now_and_then(p, id, &format!("Getting {name}. It opens by itself when it's here."));
        let t = |k: &str| part[k].as_str().unwrap_or("");
        install(p, &[id, t("version"), t("url"), t("sha256"), t("os"), t("path")])
    });
    if let Err(e) = &r {
        let _ = std::fs::remove_file(p.run.join(format!("hearth-part-{id}.said")));
        notify_now_and_then(p, &format!("{id}-failed"), &format!("An app you had before isn't on this system yet, and couldn't be downloaded: {e}. Open it again to try again, or get it in the Store."));
    }
    r
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let p = Parts::here();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    // (path and run come before every start of an app: only what goes wrong with those is a line)
    let did = hearth_init::did::begin("store-part", &args, &["path", "run", "status", "ok", ""], &["path", "run", "failed", "install", "remove", "previous", "retry"]);
    let r: Result<(), String> = match a.as_slice() {
        ["path", id, builtin] => {
            println!("{}", p.chosen(id, builtin));
            Ok(())
        }
        ["run", id, builtin, ..] => run(&p, id, builtin, &args[3..]),
        ["failed", id] => {
            if let Some(t) = p.failed(id) {
                notify(&t);
            }
            Ok(())
        }
        ["ok", id] => {
            p.ok(id);
            Ok(())
        }
        ["retry", id] => {
            p.retry(id);
            Ok(())
        }
        ["remove", id] => p.remove(id, Path::new(&std::env::var("HOME").unwrap_or_else(|_| "/".into()))).map_err(|e| e.to_string()),
        ["previous", id] => p.previous(id).map(|v| println!("{v}")),
        ["status"] => {
            println!("{}", p.status(None));
            Ok(())
        }
        ["status", id] => {
            println!("{}", p.status(Some(id)));
            Ok(())
        }
        ["install", rest @ ..] => install(&p, rest),
        _ => {
            eprintln!("hearth-part path | run | failed | ok | install | retry | remove | previous | status");
            exit(2)
        }
    };
    did.end(&r);
    if let Err(e) = r {
        eprintln!("hearth-part: {e}");
        exit(1);
    }
}
