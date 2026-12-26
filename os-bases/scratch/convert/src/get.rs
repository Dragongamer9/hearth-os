//! Getting things: a distribution's own smallest system, as it publishes it (an OCI image, each part checked by its SHA-256), and files.

use std::path::Path;
use std::process::Command;

use serde_json::Value;
use sha2::{Digest, Sha256};

type R<T> = Result<T, String>;

fn curl(args: &[&str]) -> R<Vec<u8>> {
    let o = Command::new("curl").args(["-fsSL", "--retry", "3", "--proto", "=https", "--connect-timeout", "20"]).args(args).output().map_err(|e| format!("curl: {e}"))?;
    if o.status.success() {
        Ok(o.stdout)
    } else {
        Err(format!("{} can't be got: {}", args.last().unwrap_or(&""), String::from_utf8_lossy(&o.stderr).trim()))
    }
}

pub fn file(url: &str, to: &Path) -> R<()> {
    curl(&["-o", &to.to_string_lossy(), url]).map(|_| ())
}

pub fn text(url: &str) -> R<String> {
    curl(&[url]).map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn sum(p: &Path) -> R<String> {
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(p).map_err(|e| e.to_string())?, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The parts of an image, the lowest first, in `to`; and which one it was (its digest).
pub fn image(host: &str, name: &str, tag: &str, to: &Path) -> R<(Vec<std::path::PathBuf>, String)> {
    // who asks is told where to get a pass for reading; anybody gets one
    let o = Command::new("curl").args(["-sSI", &format!("https://{host}/v2/{name}/manifests/{tag}")]).output().map_err(|e| e.to_string())?;
    let h = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut pass = None;
    if let Some(l) = h.lines().find(|l| l.to_lowercase().starts_with("www-authenticate: bearer")) {
        let get = |k: &str| l.split(&format!("{k}=\"")).nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
        let t: Value = serde_json::from_str(&text(&format!("{}?service={}&scope=repository:{name}:pull", get("realm"), get("service")))?).map_err(|e| e.to_string())?;
        pass = t["token"].as_str().or(t["access_token"].as_str()).map(|t| format!("Authorization: Bearer {t}"));
    }
    let accept =
        "Accept: application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json";
    let ask = |what: &str, more: &[&str]| -> R<Vec<u8>> {
        let url = format!("https://{host}/v2/{name}/{what}");
        let mut a = vec!["-H", accept];
        if let Some(p) = &pass {
            a.extend(["-H", p.as_str()]);
        }
        a.extend(more);
        a.push(&url);
        curl(&a)
    };
    let raw = ask(&format!("manifests/{tag}"), &[])?;
    let digest: String = Sha256::digest(&raw).iter().map(|b| format!("{b:02x}")).collect();
    let mut m: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    if let Some(l) = m["manifests"].as_array() {
        let d = l.iter().find(|x| x["platform"]["architecture"] == "amd64" && x["platform"]["os"] == "linux").and_then(|x| x["digest"].as_str()).ok_or("there's none for this kind of PC")?.to_string();
        m = serde_json::from_slice(&ask(&format!("manifests/{d}"), &[])?).map_err(|e| e.to_string())?;
    }
    let mut out = Vec::new();
    for l in m["layers"].as_array().ok_or("the image has no parts")? {
        let d = l["digest"].as_str().unwrap_or("");
        let p = to.join(d.replace(':', "-"));
        ask(&format!("blobs/{d}"), &["-o", &p.to_string_lossy()])?;
        if format!("sha256:{}", sum(&p)?) != d {
            return Err(format!("a part of {name} isn't what it should be"));
        }
        out.push(p);
    }
    Ok((out, digest))
}
