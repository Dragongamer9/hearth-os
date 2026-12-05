//! hearth-link: the Hearth Link service and its command line.
//!
//!   hearth-link serve                   the service (the systemd user unit hearth-link.service runs this)
//!   hearth-link call <command> [JSON]   one request to the running service (what the UI sends), its answer as JSON
//!   hearth-link status                  = call status
//!   hearth-link id                      this device's id (its public key)
//!   hearth-link moon-session HOST APP           Moonlight in its private network (moonlight.rs starts this)
//!   hearth-link on PEER [--what W] [--secs N] [--input-env] -- PROGRAM ARGS...
//!                                       runs a Settings program on another of your PCs (remote_settings.rs): stdin
//!                                       goes there, its output and exit code come back

use serde_json::Value;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        Some("serve") => serve(),
        Some("call") => {
            let cmd = args.get(2).cloned().unwrap_or_default();
            let a: Value = args.get(3).and_then(|s| serde_json::from_str(s).ok()).unwrap_or(serde_json::json!({}));
            let t = std::env::var("HEARTH_LINK_CALL_TIMEOUT").ok().and_then(|t| t.parse().ok()).unwrap_or(120);
            print_result(hearth_link::ipc::call(&cmd, a, t))
        }
        Some("on") => on(&args[2..]),
        Some("moon-session") => hearth_link::moonlight::moon_session(&args[2..]),
        Some("status") => print_result(hearth_link::ipc::call("status", serde_json::json!({}), 20)),
        Some("id") => match hearth_link::state::load_or_make_key(&hearth_link::home_dir()) {
            Ok(k) => { println!("{}", k.public()); 0 }
            Err(e) => { eprintln!("{e}"); 1 }
        },
        _ => {
            eprintln!("usage: hearth-link serve | call <command> [JSON] | status | id");
            2
        }
    };
    std::process::exit(code);
}

/// `hearth-link on PEER ... -- PROGRAM ARGS`: as if PROGRAM ran here (its stdout, stderr and exit code).
fn on(args: &[String]) -> i32 {
    use std::io::{Read, Write};
    let Some(peer) = args.first().cloned() else { eprintln!("usage: hearth-link on PEER -- PROGRAM ARGS"); return 2 };
    let (mut what, mut secs, mut input_env) = (String::new(), 120u64, false);
    let mut i = 1;
    while i < args.len() && args[i] != "--" {
        match args[i].as_str() {
            "--what" => { what = args.get(i + 1).cloned().unwrap_or_default(); i += 1; }
            "--secs" => { secs = args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(120); i += 1; }
            "--input-env" => input_env = true,
            _ => {}
        }
        i += 1;
    }
    let cmd: Vec<String> = args.iter().skip(i + 1).cloned().collect();
    if cmd.is_empty() { eprintln!("usage: hearth-link on PEER -- PROGRAM ARGS"); return 2; }
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if input_env && input.is_empty() { input = std::env::var("HEARTH_INPUT").unwrap_or_default(); }
    let a = serde_json::json!({"peer": peer, "cmd": cmd, "input": input, "inputEnv": input_env, "what": what, "secs": secs});
    match hearth_link::ipc::call("settings.remote", a, secs + 260) {
        Ok(v) if v.get("error").is_none() => {
            let _ = std::io::stdout().write_all(v["out"].as_str().unwrap_or("").as_bytes());
            let _ = std::io::stderr().write_all(v["err"].as_str().unwrap_or("").as_bytes());
            v["code"].as_i64().unwrap_or(1) as i32
        }
        Ok(v) => { eprintln!("{}", v["error"].as_str().unwrap_or("That PC couldn't be asked")); 1 }
        Err(e) => { eprintln!("{e}"); 1 }
    }
}

fn print_result(r: Result<Value, String>) -> i32 {
    match r {
        Ok(v) => { println!("{}", serde_json::to_string(&v).unwrap_or_default()); 0 }
        Err(e) => { println!("{}", serde_json::json!({"error": e})); 1 }
    }
}

fn serve() -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() { Ok(r) => r, Err(e) => { eprintln!("{e}"); return 1; } };
    rt.block_on(async {
        let node = match hearth_link::node::Node::start().await { Ok(n) => n, Err(e) => { eprintln!("hearth-link: {e}"); return 1; } };
        node.spawn_all();
        let path = hearth_link::socket_path();
        let n2 = node.clone();
        tokio::spawn(async move { if let Err(e) = hearth_link::ipc::serve(n2, &path).await { eprintln!("hearth-link: {e}"); std::process::exit(1); } });
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals");
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
        node.shutdown().await;
        let _ = std::fs::remove_file(hearth_link::socket_path());
        0
    })
}
