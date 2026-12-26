//! `scanimage`: scanners that need no driver (AirScan, also called eSCL: nearly every scanner and all-in-one since about 2013), on the
//! home network or on a USB cable (usbprint.rs). It talks to the scanner itself, with curl; there's no service and no SANE. The
//! parts of SANE's scanimage that Settings and "Scan to PDF" use:
//!   scanimage -L · -d DEVICE -A · -d DEVICE [--resolution N] [--mode M] [--source S] [--format=png|jpeg] [-o FILE | --batch=FILE%03d]

use crate::{mdns, option, usbprint, Bad, R};
use std::io::Write;
use std::process::Command;
use std::time::Duration;

/// Every tag of a page of XML in order: (name without its prefix, the text up to the next tag); "/name" for an end.
fn tags(x: &str) -> Vec<(String, String)> {
    x.split('<').skip(1).filter_map(|p| {
        let (tag, text) = p.split_once('>')?;
        if tag.starts_with(['?', '!']) {
            return None;
        }
        let end = tag.starts_with('/');
        let name = tag.trim_start_matches('/').split([' ', '\t', '\r', '\n', '/']).next()?.rsplit(':').next()?.to_string();
        let text = text.trim().replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
        Some((if end { format!("/{name}") } else { name }, text))
    }).collect()
}

/// A place a page can be put.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// as scanimage says it: Flatbed, ADF, ADF Duplex
    pub name: &'static str,
    pub dpi: Vec<u32>,
    pub modes: Vec<&'static str>,
    /// the biggest page, in 300ths of an inch
    pub size: (u32, u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Can {
    pub model: String,
    pub sources: Vec<Source>,
}

const USUAL: [u32; 6] = [75, 100, 150, 200, 300, 600];

pub fn can(xml: &str) -> Option<Can> {
    let all = tags(xml);
    if !all.iter().any(|t| t.0 == "ScannerCapabilities") {
        return None;
    }
    let first = |t: &[(String, String)], n: &str| t.iter().find(|x| x.0 == n).map(|x| x.1.clone()).unwrap_or_default();
    let mut c = Can { model: first(&all, "MakeAndModel"), ..Default::default() };
    for (tag, name) in [("PlatenInputCaps", "Flatbed"), ("AdfSimplexInputCaps", "ADF"), ("AdfDuplexInputCaps", "ADF Duplex")] {
        let Some(a) = all.iter().position(|t| t.0 == tag) else { continue };
        let b = all[a..].iter().position(|t| t.0 == format!("/{tag}")).map(|n| a + n).unwrap_or(all.len());
        let t = &all[a..b];
        let mut dpi: Vec<u32> = t.iter().filter(|x| x.0 == "XResolution").filter_map(|x| x.1.parse().ok()).collect();
        if dpi.is_empty() {
            // One that takes any between two.
            let n = |k: &str| t.iter().position(|x| x.0 == "XResolutionRange").and_then(|i| first(&t[i..], k).parse::<u32>().ok());
            if let (Some(lo), Some(hi)) = (n("Min"), n("Max")) {
                dpi = USUAL.into_iter().filter(|d| (lo..=hi).contains(d)).collect();
            }
        }
        dpi.sort();
        dpi.dedup();
        let modes: Vec<&str> = t.iter().filter(|x| x.0 == "ColorMode").filter_map(|x| MODES.iter().find(|m| m.1 == x.1).map(|m| m.0)).collect();
        let modes = MODES.iter().map(|m| m.0).filter(|m| modes.contains(m)).collect();
        c.sources.push(Source { name, dpi, modes, size: (first(t, "MaxWidth").parse().unwrap_or(2550), first(t, "MaxHeight").parse().unwrap_or(3300)) });
    }
    (!c.sources.is_empty()).then_some(c)
}

const MODES: [(&str, &str); 3] = [("Color", "RGB24"), ("Gray", "Grayscale8"), ("Lineart", "BlackAndWhite1")];

/// What a scanner is asked for.
pub fn wish(s: &Source, mode: &str, dpi: u32) -> String {
    let color = MODES.iter().find(|m| m.0 == mode).map(|m| m.1).unwrap_or("RGB24");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<scan:ScanSettings xmlns:scan=\"http://schemas.hp.com/imaging/escl/2011/05/03\" xmlns:pwg=\"http://www.pwg.org/schemas/2010/12/sm\">\
<pwg:Version>2.0</pwg:Version><pwg:ScanRegions><pwg:ScanRegion><pwg:Height>{}</pwg:Height><pwg:ContentRegionUnits>escl:ThreeHundredthsOfInches</pwg:ContentRegionUnits>\
<pwg:Width>{}</pwg:Width><pwg:XOffset>0</pwg:XOffset><pwg:YOffset>0</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions><pwg:InputSource>{}</pwg:InputSource>\
<scan:ColorMode>{color}</scan:ColorMode><scan:XResolution>{dpi}</scan:XResolution><scan:YResolution>{dpi}</scan:YResolution><pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat>\
<scan:DocumentFormatExt>image/jpeg</scan:DocumentFormatExt>{}</scan:ScanSettings>",
        s.size.1, s.size.0, if s.name == "Flatbed" { "Platen" } else { "Feeder" }, match s.name { "ADF" => "<scan:Duplex>false</scan:Duplex>", "ADF Duplex" => "<scan:Duplex>true</scan:Duplex>", _ => "" }
    )
}

/// One question with curl: (the number it answered with, its Location, what came). A scanner's own certificate is made by itself, so
/// it can't be checked against anything; it's only ever asked on the home network.
fn http(url: &str, body: Option<&str>, method: Option<&str>, seconds: u32) -> Result<(u32, String, Vec<u8>), String> {
    let mut c = Command::new("curl");
    c.args(["-ksS", "--proto", "=http,https", "--noproxy", "*", "--max-time", &seconds.to_string(), "-D", "/dev/stderr", "-o", "-"]);
    if let Some(m) = method {
        c.args(["-X", m]);
    }
    if body.is_some() {
        c.args(["-H", "Content-Type: text/xml", "-H", "Expect:", "--data-binary", "@-"]);
    }
    let mut p = c.arg("--").arg(url).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    let _ = p.stdin.take().map(|mut i| i.write_all(body.unwrap_or("").as_bytes()));
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&o.stderr).to_string();
    if !o.status.success() {
        return Err(said.lines().find_map(|l| l.split_once("curl: ")).map(|l| l.1.to_string()).unwrap_or("the scanner didn't answer".into()));
    }
    let code = said.lines().rev().find_map(|l| l.strip_prefix("HTTP/")?.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0);
    let place = said.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("location")).map(|(_, v)| v.trim().to_string())).unwrap_or_default();
    Ok((code, place, o.stdout))
}

/// `escl:http://192.168.1.5:80/eSCL` -> the address.
fn address(device: &str) -> R<&str> {
    let a = device.strip_prefix("escl:").filter(|a| a.starts_with("http://") || a.starts_with("https://")).ok_or("that isn't a scanner this PC can use without a driver")?;
    Ok(a.trim_end_matches('/'))
}

fn capabilities(address: &str, seconds: u32) -> Result<Can, String> {
    let (code, _, b) = http(&format!("{address}/ScannerCapabilities"), None, None, seconds)?;
    if code != 200 {
        return Err(format!("the scanner answered {code}"));
    }
    can(&String::from_utf8_lossy(&b)).ok_or("the scanner's answer makes no sense".into())
}

fn list() {
    let mut out: Vec<(String, String)> = Vec::new();
    for p in usbprint::plugged_in() {
        let a = format!("http://localhost:{}/eSCL", p.port);
        if let Ok(c) = capabilities(&a, 8) {
            out.push((format!("escl:{a}"), format!("{} on a USB cable", if c.model.is_empty() { &p.name } else { &c.model })));
        }
    }
    let mut found = mdns::browse(&["_uscan._tcp", "_uscans._tcp"], Duration::from_secs(4)).unwrap_or_default();
    // One that offers both kinds of address is listed once.
    found.sort_by_key(|s| s.kind != "_uscan._tcp");
    let mut seen = Vec::new();
    for s in found {
        let name = mdns::instance(&s.full);
        let Some(ip) = s.addrs.iter().find(|a| a.is_ipv4()) else { continue };
        if seen.contains(&name) || s.port == 0 {
            continue;
        }
        seen.push(name.clone());
        let rs = s.txt.get("rs").map(|r| r.trim_matches('/')).filter(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))).unwrap_or("eSCL");
        let model = s.txt.get("ty").filter(|t| !t.is_empty()).cloned().unwrap_or(name);
        out.push((format!("escl:{}://{ip}:{}/{rs}", if s.kind == "_uscans._tcp" { "https" } else { "http" }, s.port), format!("{model} on the network")));
    }
    for (d, n) in out {
        println!("device `{d}' is a {}", n.replace(['\n', '\r'], " "));
    }
    print!("{}", with_a_driver());
}

/// SANE's own scanimage, for scanners that need a driver of theirs (recipes/build.d/pr-sane.sh).
const SANE: &str = "/usr/libexec/hearth/sane/scanimage";

/// Its lines for the scanners it finds. Asked only when one of those is plugged in (udev marks it), since looking means trying every driver;
/// SANE_CONFIG_DIR: a test says itself which.
fn with_a_driver() -> String {
    let marked = std::fs::read_dir("/run/udev/data").into_iter().flatten().flatten().any(|e| {
        e.file_name().to_string_lossy().starts_with("c189:") && std::fs::read_to_string(e.path()).is_ok_and(|t| t.lines().any(|l| l == "E:HEARTH_SCANNER=1"))
    });
    if !marked && std::env::var_os("SANE_CONFIG_DIR").is_none() {
        return String::new();
    }
    let o = std::process::Command::new(SANE).arg("-L").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    o.map(|o| only_devices(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}
fn only_devices(said: &str) -> String {
    said.lines().filter(|l| l.starts_with("device `")).map(|l| format!("{l}\n")).collect()
}

/// Pages until there are no more: each given to `page`, how many there were.
fn pages(address: &str, wish: &str, many: bool, mut page: impl FnMut(usize, Vec<u8>) -> R) -> R<usize> {
    let mut job = Err("the scanner is busy with something else".to_string());
    for _ in 0..10 {
        let (code, place, _) = http(&format!("{address}/ScanJobs"), Some(wish), None, 60)?;
        match code {
            201 if !place.is_empty() => {
                // A whole address or only a path: the path is what counts (a scanner may name itself in its own way).
                let path = place.split_once("://").map(|(_, r)| r.split_once('/').map(|(_, p)| format!("/{p}")).unwrap_or_default()).unwrap_or(place);
                let (scheme, rest) = address.split_once("://").unwrap_or(("http", address));
                job = Ok(format!("{scheme}://{}{}", rest.split('/').next().unwrap_or(rest), path.trim_end_matches('/')));
                break;
            }
            503 => std::thread::sleep(Duration::from_secs(2)),
            409 => return Err("the scanner says the feeder is empty, or its lid is open".into()),
            c => return Err(format!("the scanner didn't take it ({c})").into()),
        }
    }
    let job = job?;
    let (mut n, mut waits) = (0, 0);
    loop {
        let (code, _, b) = http(&format!("{job}/NextDocument"), None, None, 300)?;
        match code {
            200 if b.len() > 2 => {
                n += 1;
                if let Err(e) = page(n, b) {
                    let _ = http(&job, None, Some("DELETE"), 10);
                    return Err(e);
                }
                if !many {
                    // (the flatbed has one page; asked again some never answer)
                    let _ = http(&job, None, Some("DELETE"), 10);
                    return Ok(n);
                }
                waits = 0;
            }
            503 if waits < 60 => {
                waits += 1;
                std::thread::sleep(Duration::from_secs(1));
            }
            200 | 404 | 410 | 409 if n > 0 => return Ok(n),
            404 | 409 | 410 => return Err("no page came: is there paper in the feeder?".into()),
            c => return Err(format!("the scanner stopped ({c})").into()),
        }
    }
}

/// `feed-%03d.jpg` with its number.
fn numbered(pattern: &str, n: usize) -> String {
    match (pattern.find("%03d"), pattern.find("%d")) {
        (Some(_), _) => pattern.replacen("%03d", &format!("{n:03}"), 1),
        (_, Some(_)) => pattern.replacen("%d", &n.to_string(), 1),
        _ => format!("{pattern}{n}"),
    }
}

pub fn command(args: &[String]) -> R {
    if args.iter().any(|a| a == "-L" || a == "--list-devices") {
        list();
        return Ok(());
    }
    let device = option(args, &["-d", "--device-name", "--device"]).ok_or("scanimage -L, or -d DEVICE [-A | --resolution N --mode M --source S --format=png|jpeg -o FILE | --batch=FILE%03d]")?;
    if !device.starts_with("escl:") && std::path::Path::new(SANE).exists() {
        use std::os::unix::process::CommandExt;
        return Err(format!("the scanner's driver doesn't start: {}", std::process::Command::new(SANE).args(args).exec()).into());
    }
    let a = address(&device)?;
    let c = capabilities(a, 20)?;
    if args.iter().any(|a| a == "-A" || a == "--all-options") {
        let some = |n: &str, v: Vec<String>, unit: &str| if let Some(f) = v.first() { println!("    --{n} {}{unit} [{f}]", v.join("|")) };
        println!("\nAll options specific to device `{device}':\n  Scan mode:");
        // What every place can: a choice that one of them can't isn't offered.
        let first = &c.sources[0];
        some("source", c.sources.iter().map(|s| s.name.into()).collect(), "");
        some("mode", first.modes.iter().filter(|m| c.sources.iter().all(|s| s.modes.contains(m))).map(|m| m.to_string()).collect(), "");
        some("resolution", first.dpi.iter().filter(|d| c.sources.iter().all(|s| s.dpi.contains(d))).map(u32::to_string).collect(), "dpi");
        return Ok(());
    }
    let batch = option(args, &["--batch", "-b"]);
    let source = option(args, &["--source"]);
    let s = match &source {
        Some(n) => c.sources.iter().find(|s| s.name.eq_ignore_ascii_case(n)).ok_or(format!("this scanner has no {n}"))?,
        // Every page in the feeder was asked for: the feeder, where there is one.
        None => c.sources.iter().find(|s| batch.is_none() || s.name != "Flatbed").unwrap_or(&c.sources[0]),
    };
    let want: u32 = option(args, &["--resolution"]).and_then(|r| r.trim_end_matches("dpi").parse().ok()).unwrap_or(150);
    // The nearest it can do.
    let dpi = s.dpi.iter().copied().min_by_key(|d| d.abs_diff(want)).unwrap_or(want);
    let mode = option(args, &["--mode"]).unwrap_or(if s.modes.contains(&"Color") { "Color" } else { s.modes.first().copied().unwrap_or("Color") }.into());
    if !s.modes.is_empty() && !s.modes.contains(&mode.as_str()) {
        return Err(format!("this scanner has no {mode}").into());
    }
    let png = option(args, &["--format"]).is_some_and(|f| f == "png");
    let file = option(args, &["-o", "--output-file"]);
    let save = |to: Option<&str>, b: Vec<u8>| -> R {
        let b = if png {
            let mut out = std::io::Cursor::new(Vec::new());
            image::load_from_memory(&b).and_then(|p| p.write_to(&mut out, image::ImageFormat::Png)).map_err(|e| format!("the picture came damaged: {e}"))?;
            out.into_inner()
        } else { b };
        match to {
            Some(t) => std::fs::write(t, b).map_err(|e| Bad(1, format!("{t}: {e}"))),
            None => std::io::stdout().write_all(&b).map_err(|e| Bad(1, e.to_string())),
        }
    };
    pages(a, &wish(s, &mode, dpi), batch.is_some() && s.name != "Flatbed", |n, b| match &batch {
        Some(p) => save(Some(&numbered(p, n)), b),
        None => save(file.as_deref(), b),
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HP: &str = r#"<?xml version="1.0" encoding="UTF-8"?><scan:ScannerCapabilities xmlns:scan="x" xmlns:pwg="y"><pwg:Version>2.63</pwg:Version><pwg:MakeAndModel>HP &amp; Co 9010</pwg:MakeAndModel>
<scan:Platen><scan:PlatenInputCaps><scan:MinWidth>8</scan:MinWidth><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3508</scan:MaxHeight><scan:SettingProfiles><scan:SettingProfile><scan:ColorModes><scan:ColorMode>Grayscale8</scan:ColorMode><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes>
<scan:SupportedResolutions><scan:DiscreteResolutions><scan:DiscreteResolution><scan:XResolution>300</scan:XResolution><scan:YResolution>300</scan:YResolution></scan:DiscreteResolution><scan:DiscreteResolution><scan:XResolution>75</scan:XResolution><scan:YResolution>75</scan:YResolution></scan:DiscreteResolution></scan:DiscreteResolutions></scan:SupportedResolutions></scan:SettingProfile></scan:SettingProfiles></scan:PlatenInputCaps></scan:Platen>
<scan:Adf><scan:AdfSimplexInputCaps><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>4200</scan:MaxHeight><scan:ColorMode>RGB24</scan:ColorMode><scan:XResolutionRange><scan:Min>100</scan:Min><scan:Max>600</scan:Max></scan:XResolutionRange></scan:AdfSimplexInputCaps></scan:Adf></scan:ScannerCapabilities>"#;

    #[test]
    fn what_a_scanner_can() {
        let c = can(HP).unwrap();
        assert_eq!(c.model, "HP & Co 9010");
        assert_eq!(c.sources[0], Source { name: "Flatbed", dpi: vec![75, 300], modes: vec!["Color", "Gray"], size: (2550, 3508) });
        assert_eq!((c.sources[1].name, c.sources[1].dpi.as_slice(), c.sources[1].size.1), ("ADF", &[100, 150, 200, 300, 600][..], 4200));
        assert!(can("<html>no</html>").is_none() && can("").is_none());
        let w = wish(&c.sources[1], "Gray", 300);
        assert!(w.contains("<pwg:InputSource>Feeder<") && w.contains("Grayscale8") && w.contains("<pwg:Height>4200<"));
        assert_eq!(numbered("/r/feed-1-%03d.jpg", 7), "/r/feed-1-007.jpg");
        let said = "device `epson2:libusb:001:004' is a Epson GT-1500 flatbed scanner\n\nNo scanners were identified. If you were expecting something\n";
        assert_eq!(only_devices(said), "device `epson2:libusb:001:004' is a Epson GT-1500 flatbed scanner\n");
        assert!(address("file:///etc/passwd").is_err() && address("escl:file:///etc/passwd").is_err());
    }

    /// A pretend scanner: busy once, then two pages from its feeder.
    #[test]
    fn two_pages_from_a_feeder() {
        use std::io::Read;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut posts, mut docs, mut asked) = (0, 0, Vec::new());
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut b = Vec::new();
                let mut k = [0u8; 4096];
                loop {
                    let n = s.read(&mut k).unwrap();
                    b.extend(&k[..n]);
                    let t = String::from_utf8_lossy(&b).to_string();
                    let Some((h, rest)) = t.split_once("\r\n\r\n") else { continue };
                    let len = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if n == 0 || rest.len() >= len { break }
                }
                let t = String::from_utf8_lossy(&b).to_string();
                let line = t.lines().next().unwrap_or("").to_string();
                let (code, more, body) = match line.split(' ').collect::<Vec<_>>()[..] {
                    ["GET", "/eSCL/ScannerCapabilities", _] => ("200 OK", String::new(), HP.as_bytes().to_vec()),
                    ["POST", ..] => {
                        posts += 1;
                        if posts == 1 { ("503 Service Unavailable", String::new(), vec![]) } else { ("201 Created", "Location: http://my-own-name.local/eSCL/ScanJobs/5\r\n".into(), vec![]) }
                    }
                    ["GET", "/eSCL/ScanJobs/5/NextDocument", _] => {
                        docs += 1;
                        if docs < 3 { ("200 OK", String::new(), format!("page {docs}").into_bytes()) } else { ("404 Not Found", String::new(), vec![]) }
                    }
                    ["GET", "/end", _] => return asked,
                    _ => ("400 Bad", String::new(), vec![]),
                };
                asked.push(line);
                s.write_all(format!("HTTP/1.1 {code}\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).unwrap();
                s.write_all(&body).unwrap();
            }
            asked
        });
        let d = std::env::temp_dir().join(format!("hearth-scan-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let words = |w: &[&str]| w.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let r = command(&words(&["-d", &format!("escl:http://127.0.0.1:{port}/eSCL"), "--format=jpeg", "--resolution", "290", &format!("--batch={}/p-%03d.jpg", d.display())]));
        assert!(r.is_ok(), "{}", r.err().map(|e| e.1).unwrap_or_default());
        assert_eq!((std::fs::read_to_string(d.join("p-001.jpg")).unwrap(), std::fs::read_to_string(d.join("p-002.jpg")).unwrap()), ("page 1".into(), "page 2".into()));
        assert!(!d.join("p-003.jpg").exists());
        let _ = http(&format!("http://127.0.0.1:{port}/end"), None, None, 5);
        assert_eq!(t.join().unwrap().iter().filter(|l| l.starts_with("POST")).count(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
