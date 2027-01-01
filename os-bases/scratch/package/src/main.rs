//! brackhorn-pack: makes a `.brackhorn` package, and looks at one.
//!
//!   brackhorn-pack key FILE                      makes a maker's key (once; keep a copy somewhere safe, nobody can make it again)
//!   brackhorn-pack make FOLDER OUT [--last FILES.json] [--key FILE]
//!                                                FOLDER has brackhorn.json and files/. --last: the version before, so the update is small.
//!                                                The key: --key, or BRACKHORN_KEY in the environment (GitHub's secrets)
//!   brackhorn-pack show FILE.brackhorn           who made it and what it may do; checks all of it

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use brackhorn_package::{copy_checked, e2s, hex, make, read_head, unhex, R};
use ed25519_dalek::SigningKey;

fn key(from: Option<&str>) -> R<SigningKey> {
    let t = match from {
        Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?,
        None => std::env::var("BRACKHORN_KEY").map_err(|_| "no key: --key FILE, or BRACKHORN_KEY in the environment (brackhorn-pack key FILE makes one)")?,
    };
    let line = t.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("");
    unhex(line).and_then(|b| b.try_into().ok()).map(|b: [u8; 32]| SigningKey::from_bytes(&b)).ok_or_else(|| "that isn't a maker's key".into())
}

fn mb(n: u64) -> String {
    if n < 10 << 20 { format!("{:.1} MB", n as f64 / 1e6) } else { format!("{} MB", n / 1_000_000) }
}

fn run(a: &[String]) -> R<()> {
    let opt = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).map(String::as_str);
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["key", file] => {
            let mut b = [0; 32];
            std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).map_err(e2s)?;
            let k = SigningKey::from_bytes(&b);
            // (never over one that's there: an app's updates are only taken from the key it came with)
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).map_err(|e| format!("{file}: {e}"))?;
            writeln!(f, "# A maker's key for .brackhorn packages. Show it to nobody, and keep a copy somewhere safe: it can't be made again.\n{}", hex(&b)).map_err(e2s)?;
            println!("Made {file}. What people can know of it: {}", hex(&k.verifying_key().to_bytes()));
            Ok(())
        }
        ["make", dir, out, ..] => {
            let m = make::make(Path::new(dir), opt("--last").map(Path::new), Path::new(out), &key(opt("--key"))?)?;
            if !m.file.as_os_str().is_empty() {
                println!("{}: {}", m.file.display(), mb(m.whole));
            }
            println!("{}: for the Store. Somebody with the version before downloads {}", m.parts.display(), mb(m.update));
            Ok(())
        }
        ["show", file] => {
            let mut f = std::fs::File::open(file).map_err(e2s)?;
            let h = read_head(&mut f)?;
            let m = &h.manifest;
            println!("{} {} by {} ({})\nSigned with {}", m.s("name"), m.s("version"), m.s("maker"), m.s("licence"), h.keys.iter().map(|k| hex(k)).collect::<Vec<_>>().join(", "));
            for (what, why, red) in m.may() {
                println!("  may: {what}{}{}", if red { " (shown in red)" } else { "" }, if why.is_empty() { String::new() } else { format!(": {why}") });
            }
            std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(h.packs_at)).map_err(e2s)?;
            for p in &m.packs {
                copy_checked(&mut f, p, &mut std::io::sink())?;
            }
            println!("{}, in {} part(s): all of it is as it was signed", mb(m.size()), m.packs.len());
            Ok(())
        }
        _ => Err("brackhorn-pack key FILE | make FOLDER OUT [--last FILES.json] [--key FILE] | show FILE.brackhorn".into()),
    }
}

fn main() {
    if let Err(e) = run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("brackhorn-pack: {e}");
        std::process::exit(1);
    }
}
