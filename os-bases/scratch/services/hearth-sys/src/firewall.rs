//! The firewall: `ufw`'s commands and answers (what Settings › Firewall, Hearth Link and the rest call), done with the
//! kernel's nftables. On from the first start: other devices can't open anything on this PC but Hearth Link (from your
//! home network). What this PC asks for itself always gets its answer, and what a network needs to work (getting an
//! address, finding devices nearby, being pinged) comes in.
//!
//!   ufw start                          loads the rules as saved (at start; firewall.service)
//!   ufw status [numbered|verbose] | enable | disable | reload | default allow|deny incoming
//!   ufw allow|deny ... | delete N | delete allow ...
//!
//! Files, in /var/lib/hearth/system/ufw (where /etc/ufw leads): ufw.conf (ENABLED=yes), rules.json; ../ufw-default
//! (/etc/default/ufw: DEFAULT_INPUT_POLICY). The rules are one nftables table of their own, hearth_fw, swapped whole:
//! a change that can't be loaded leaves the ones before in place.

use crate::store;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

const TABLE: &str = "hearth_fw";
const LOCAL: [&str; 6] = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "fe80::/10", "fc00::/7"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub allow: bool,
    /// "" = any
    pub from: String,
    /// "22" or "6000:6010"; "" = any
    pub port: String,
    /// tcp, udp; "" = both
    pub proto: String,
    pub iface: String,
    pub comment: String,
    /// 4 or 6: only for that kind of address (its other row was taken away); 0 = both
    pub only: u8,
}

impl Rule {
    fn same(&self, o: &Rule) -> bool {
        (self.allow, &self.from, &self.port, &self.proto, &self.iface) == (o.allow, &o.from, &o.port, &o.proto, &o.iface)
    }
    fn json(&self) -> Value {
        json!({"allow": self.allow, "from": self.from, "port": self.port, "proto": self.proto, "on": self.iface, "comment": self.comment, "only": self.only})
    }
    /// Read back from the file: checked as strictly as one typed in.
    fn read(v: &Value) -> Option<Rule> {
        let s = |k: &str| v[k].as_str().map(str::to_string);
        let r = Rule { allow: v["allow"].as_bool()?, from: s("from")?, port: s("port")?, proto: s("proto")?, iface: s("on")?, comment: s("comment").unwrap_or_default(), only: v["only"].as_u64().filter(|n| [4, 6].contains(n)).unwrap_or(0) as u8 };
        (good_net(&r.from) && good_port(&r.port) && ["", "tcp", "udp"].contains(&r.proto.as_str()) && good_iface(&r.iface) && good_comment(&r.comment)).then_some(r)
    }
}

fn good_port(p: &str) -> bool {
    let n = |x: &str| x.parse::<u16>().ok().filter(|n| *n > 0 && x.bytes().all(|b| b.is_ascii_digit()));
    p.is_empty() || n(p).is_some() || p.split_once(':').is_some_and(|(a, b)| matches!((n(a), n(b)), (Some(a), Some(b)) if a < b))
}
fn good_net(f: &str) -> bool {
    if f.is_empty() {
        return true;
    }
    let (ip, len) = f.split_once('/').unwrap_or((f, ""));
    match ip.parse::<std::net::IpAddr>() {
        Ok(a) => len.is_empty() && !f.contains('/') || len.parse::<u8>().is_ok_and(|l| l <= if a.is_ipv4() { 32 } else { 128 }),
        Err(_) => false,
    }
}
fn good_iface(i: &str) -> bool {
    i.len() < 16 && i.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}
fn good_comment(c: &str) -> bool {
    c.len() <= 120 && !c.chars().any(|c| c.is_control() || c == '"' || c == '\\' || c == '\'')
}

/// The words after allow or deny: `22/tcp`, `80`, or `in on IF proto P from NET to any port N comment TEXT`.
pub fn parse_rule(allow: bool, words: &[String]) -> Result<Rule, String> {
    let mut r = Rule { allow, ..Default::default() };
    let mut w = words.iter().map(String::as_str).peekable();
    let bad = |x: &str| format!("ERROR: Bad {x}");
    while let Some(k) = w.next() {
        let mut arg = || w.next().ok_or(format!("ERROR: {k} needs a value"));
        match k {
            "in" => {}
            "on" => r.iface = arg()?.into(),
            "proto" => r.proto = arg()?.into(),
            "from" => {
                let f = arg()?;
                r.from = if f == "any" { String::new() } else { f.into() };
            }
            "to" => {
                if arg()? != "any" {
                    return Err("ERROR: only \"to any\" is known here".into());
                }
            }
            "port" => r.port = arg()?.into(),
            "comment" => r.comment = arg()?.into(),
            "any" => r.proto = String::new(),
            p if r.port.is_empty() && p.starts_with(|c: char| c.is_ascii_digit()) => {
                let (a, b) = p.split_once('/').unwrap_or((p, ""));
                (r.port, r.proto) = (a.into(), b.into());
            }
            other => return Err(format!("ERROR: '{other}' isn't something a rule says")),
        }
    }
    if !good_port(&r.port) {
        return Err(bad("port"));
    }
    if !["", "tcp", "udp"].contains(&r.proto.as_str()) {
        return Err(bad("protocol"));
    }
    if r.port.contains(':') && r.proto.is_empty() {
        return Err("ERROR: Must specify 'tcp' or 'udp' with multiple ports".into());
    }
    if !good_net(&r.from) {
        return Err(bad("source address"));
    }
    if !good_iface(&r.iface) {
        return Err(bad("interface name"));
    }
    if !good_comment(&r.comment) {
        return Err(bad("comment"));
    }
    if r.port.is_empty() && r.from.is_empty() && r.iface.is_empty() {
        return Err("ERROR: a rule needs a port, an address or an interface".into());
    }
    Ok(r)
}

pub struct Firewall {
    pub on: bool,
    pub deny: bool,
    pub rules: Vec<Rule>,
}

/// A new system's: on, and Hearth Link from your home network.
fn fresh() -> Vec<Rule> {
    LOCAL.iter().map(|n| Rule { allow: true, from: n.to_string(), port: "47740:47741".into(), proto: "udp".into(), iface: String::new(), comment: "Hearth Link (kept by Hearth)".into(), only: 0 }).collect()
}

fn conf() -> std::path::PathBuf {
    store::file("ufw/ufw.conf")
}
fn policy_file() -> std::path::PathBuf {
    store::file("ufw-default")
}
fn rules_file() -> std::path::PathBuf {
    store::file("ufw/rules.json")
}

fn parse_rules(t: &str) -> Option<Vec<Rule>> {
    serde_json::from_str::<Value>(t).ok()?["rules"].as_array()?.iter().map(Rule::read).collect()
}

impl Firewall {
    pub fn load() -> Result<Firewall, String> {
        let on = store::read_checked(&conf(), |t| store::pairs(t).iter().any(|(k, v)| k == "ENABLED" && (v == "yes" || v == "no")))?;
        let policy = store::read_checked(&policy_file(), |t| store::pairs(t).iter().any(|(k, _)| k == "DEFAULT_INPUT_POLICY"))?;
        let rules = store::read_checked(&rules_file(), |t| parse_rules(t).is_some())?;
        Ok(Firewall {
            on: on.is_none_or(|t| store::pairs(&t).contains(&("ENABLED".into(), "yes".into()))),
            deny: policy.is_none_or(|t| !store::pairs(&t).contains(&("DEFAULT_INPUT_POLICY".into(), "ACCEPT".into()))),
            rules: rules.and_then(|t| parse_rules(&t)).unwrap_or_else(fresh),
        })
    }

    fn save(&self) -> Result<(), String> {
        store::write(&rules_file(), &(serde_json::to_string_pretty(&json!({"rules": self.rules.iter().map(Rule::json).collect::<Vec<_>>()})).unwrap_or_default() + "\n"))?;
        store::write(&policy_file(), &format!("DEFAULT_INPUT_POLICY=\"{}\"\nDEFAULT_OUTPUT_POLICY=\"ACCEPT\"\n", if self.deny { "DROP" } else { "ACCEPT" }))?;
        store::write(&conf(), &format!("ENABLED={}\n", if self.on { "yes" } else { "no" }))
    }

    /// The whole table for nft: made new in one step (the old one goes and this one comes, or nothing changes).
    pub fn script(&self) -> String {
        let mut s = format!("table inet {TABLE}\ndelete table inet {TABLE}\n");
        if !self.on {
            return s;
        }
        s += &format!("table inet {TABLE} {{\n  chain input {{\n    type filter hook input priority 0; policy {};\n", if self.deny { "drop" } else { "accept" });
        s += "    iifname \"lo\" accept\n    ct state established,related accept\n    ct state invalid drop\n";
        // What a network needs: pings and IPv6's own messages, an address (DHCP), devices nearby (mDNS, SSDP).
        s += "    icmp type { echo-request, destination-unreachable, time-exceeded, parameter-problem } accept\n";
        s += "    icmpv6 type { echo-request, destination-unreachable, packet-too-big, time-exceeded, parameter-problem, nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert, mld-listener-query } accept\n";
        s += "    udp sport 67 udp dport 68 accept\n    ip6 saddr fe80::/10 udp dport 546 accept\n";
        s += "    ip daddr 224.0.0.251 udp dport 5353 accept\n    ip6 daddr ff02::fb udp dport 5353 accept\n    ip daddr 239.255.255.250 udp dport 1900 accept\n";
        // Windows PCs answering "who's there?" (WS-Discovery): only to the one port wsdd asks from (programs/wsdd).
        s += "    ip daddr 239.255.255.250 udp dport 3702 accept\n    udp sport 3702 udp dport 3703 accept\n";
        // A hotspot this PC makes: NetworkManager's own table (nm-shared-...) can't let in what this one drops.
        s += "    ip daddr 10.42.0.0/16 udp dport { 53, 67 } accept\n    ip daddr 10.42.0.0/16 tcp dport 53 accept\n    udp sport 68 udp dport 67 ip daddr 255.255.255.255 fib daddr type broadcast accept\n";
        for r in &self.rules {
            s += "    ";
            if r.only != 0 {
                s += &format!("meta nfproto ipv{} ", r.only);
            }
            if !r.iface.is_empty() {
                s += &format!("iifname \"{}\" ", r.iface);
            }
            if !r.from.is_empty() {
                s += &format!("{} saddr {} ", if r.from.contains(':') { "ip6" } else { "ip" }, r.from);
            }
            let port = r.port.replace(':', "-");
            match (r.proto.as_str(), port.is_empty()) {
                ("", true) => {}
                ("", false) => s += &format!("meta l4proto {{ tcp, udp }} th dport {port} "),
                (p, true) => s += &format!("meta l4proto {p} "),
                (p, false) => s += &format!("{p} dport {port} "),
            }
            s += if r.allow { "accept\n" } else { "drop\n" };
        }
        s + "  }\n}\n"
    }

    fn apply(&self) -> Result<(), String> {
        let mut c = Command::new("/bin/nft").args(["-f", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ERROR: nft isn't here ({e})"))?;
        if let Some(mut i) = c.stdin.take() {
            i.write_all(self.script().as_bytes()).map_err(|e| e.to_string())?;
        }
        let o = c.wait_with_output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(format!("ERROR: the rules couldn't be loaded: {}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(""))) }
    }

    /// (To, Action, From, comment) as ufw shows a rule: IPv6's rows say (v6), and one for everyone has both rows.
    fn rows(&self) -> Vec<(usize, String, String, String, String)> {
        let mut four = Vec::new();
        let mut six = Vec::new();
        for (n, r) in self.rules.iter().enumerate() {
            let mut to = if r.port.is_empty() { "Anywhere".to_string() } else { r.port.clone() };
            if !r.proto.is_empty() {
                to += &format!("/{}", r.proto);
            }
            let on = if r.iface.is_empty() { String::new() } else { format!(" on {}", r.iface) };
            let act = if r.allow { "ALLOW" } else { "DENY" }.to_string();
            if r.from.contains(':') {
                six.push((n, format!("{to}{on}"), act, r.from.clone(), r.comment.clone()));
            } else {
                if r.only != 6 {
                    four.push((n, format!("{to}{on}"), act.clone(), if r.from.is_empty() { "Anywhere".into() } else { r.from.clone() }, r.comment.clone()));
                }
                if r.from.is_empty() && r.only != 4 {
                    six.push((n, format!("{to} (v6){on}"), act, "Anywhere (v6)".into(), r.comment.clone()));
                }
            }
        }
        four.extend(six);
        four
    }

    pub fn status(&self, how: &str) -> String {
        if !self.on {
            return "Status: inactive\n".into();
        }
        let mut s = String::from("Status: active\n");
        if how == "verbose" {
            s += &format!("Logging: off\nDefault: {} (incoming), allow (outgoing), disabled (routed)\nNew profiles: skip\n", if self.deny { "deny" } else { "allow" });
        }
        let rows = self.rows();
        if rows.is_empty() {
            return s;
        }
        let num = how == "numbered";
        let (pad, act) = if num { ("     ", " IN") } else { ("", "") };
        s += &format!("\n{pad}{:<26} {:<11} {}\n{pad}{:<26} {:<11} {}\n", "To", "Action", "From", "--", "------", "----");
        for (i, (_, to, action, from, comment)) in rows.iter().enumerate() {
            let c = if comment.is_empty() { String::new() } else { format!(" # {comment}") };
            let head = if num { format!("[{:>2}] ", i + 1) } else { String::new() };
            s += format!("{head}{to:<26} {:<11} {from:<26}{c}", format!("{action}{act}")).trim_end();
            s += "\n";
        }
        s + "\n"
    }

    /// Takes away row N of `status numbered`. A rule for everyone is two rows, one for each kind of address: the other
    /// one stays until it's taken away too, so the numbers move the way ufw's do.
    fn delete_row(&mut self, n: usize) -> Result<(), String> {
        let (at, _, _, from, _) = self.rows().get(n.wrapping_sub(1)).cloned().ok_or("ERROR: Could not find rule")?;
        let six = from.ends_with("(v6)");
        let r = &mut self.rules[at];
        if r.from.is_empty() && r.only == 0 {
            r.only = if six { 4 } else { 6 };
        } else {
            self.rules.remove(at);
        }
        Ok(())
    }
}

pub fn command(args: &[String]) -> Result<(), String> {
    let args: Vec<String> = args.iter().filter(|a| *a != "--force" && *a != "-f").cloned().collect();
    let w: Vec<&str> = args.iter().map(String::as_str).collect();
    if matches!(w.as_slice(), ["version"] | ["--version"]) {
        println!("ufw (Hearth's own, on nftables)");
        return Ok(());
    }
    if !cfg!(test) && unsafe { libc::geteuid() } != 0 {
        return Err("ERROR: You need to be root to run this script".into());
    }
    let mut f = match Firewall::load() {
        Ok(f) => f,
        // At start, rules that can't be read must not leave the PC open: closed but for the basics, nothing saved.
        Err(e) if w == ["start"] => {
            eprintln!("{e}: the firewall is on with nothing let in");
            return Firewall { on: true, deny: true, rules: Vec::new() }.apply();
        }
        Err(e) => return Err(format!("ERROR: {e}")),
    };
    let said = match w.as_slice() {
        ["start"] => {
            f.apply()?;
            println!("{}", if f.on { "on" } else { "off" });
            return Ok(());
        }
        ["status"] => {
            print!("{}", f.status(""));
            return Ok(());
        }
        ["status", how] => {
            print!("{}", f.status(how));
            return Ok(());
        }
        ["enable"] => {
            f.on = true;
            "Firewall is active and enabled on system startup".to_string()
        }
        ["disable"] => {
            f.on = false;
            "Firewall stopped and disabled on system startup".into()
        }
        ["reload"] => "Firewall reloaded".into(),
        ["default", p @ ("allow" | "deny" | "reject")] | ["default", p @ ("allow" | "deny" | "reject"), "incoming"] => {
            f.deny = *p != "allow";
            format!("Default incoming policy changed to '{p}'")
        }
        ["delete", n] if n.parse::<usize>().is_ok() => {
            f.delete_row(n.parse().unwrap_or(0))?;
            "Rule deleted".into()
        }
        ["delete", a @ ("allow" | "deny"), ..] => {
            let r = parse_rule(*a == "allow", &args[2..])?;
            let n = f.rules.len();
            f.rules.retain(|x| !x.same(&r));
            if f.rules.len() == n {
                println!("Could not delete non-existent rule");
                return Ok(());
            }
            "Rule deleted".into()
        }
        [a @ ("allow" | "deny"), ..] if w.len() > 1 => {
            let r = parse_rule(*a == "allow", &args[1..])?;
            match f.rules.iter_mut().find(|x| x.same(&r)) {
                Some(x) if x.comment == r.comment && x.only == 0 => {
                    println!("Skipping adding existing rule");
                    return Ok(());
                }
                Some(x) => {
                    (x.comment, x.only) = (r.comment, 0);
                    "Rule updated".into()
                }
                None => {
                    f.rules.push(r);
                    "Rule added".into()
                }
            }
        }
        _ => return Err("ERROR: Invalid syntax (status, enable, disable, reload, default, allow, deny, delete)".into()),
    };
    // Loaded first: rules the kernel won't take are never saved.
    f.apply()?;
    f.save()?;
    println!("{said}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn rules_as_hearth_writes_them() {
        let r = parse_rule(true, &v("proto udp from 192.168.0.0/16 to any port 47740:47741 comment hearth-hearth")).unwrap();
        assert_eq!((r.proto.as_str(), r.from.as_str(), r.port.as_str(), r.comment.as_str()), ("udp", "192.168.0.0/16", "47740:47741", "hearth-hearth"));
        assert_eq!(parse_rule(true, &v("in on hearth0")).unwrap().iface, "hearth0");
        assert_eq!(parse_rule(true, &v("22/tcp")).unwrap().port, "22");
        assert_eq!(parse_rule(true, &v("proto tcp from any to any port 22")).unwrap().from, "");
        for bad in ["", "99999/tcp", "0/tcp", "22/icmp", "from 300.1.1.1", "in on eth0\"", "proto tcp from any to any port 1;drop", "6000:6010", "from 10.0.0.0/33", "in on"] {
            assert!(parse_rule(true, &v(bad)).is_err(), "{bad}");
        }
        assert!(parse_rule(true, &["22".into(), "comment".into(), "a\" accept\n".into()]).is_err(), "a comment can't add a rule");
    }

    #[test]
    fn status_reads_the_way_settings_expects() {
        let mut f = Firewall { on: true, deny: true, rules: vec![parse_rule(true, &v("22/tcp comment SSH")).unwrap(), parse_rule(true, &v("in on tailscale0")).unwrap()] };
        let t = f.status("numbered");
        assert!(t.starts_with("Status: active\n"));
        let rows: Vec<&str> = t.lines().filter(|l| l.starts_with('[')).collect();
        assert_eq!(rows.len(), 4, "{t}");
        assert_eq!(rows[0].split_whitespace().collect::<Vec<_>>().join(" "), "[ 1] 22/tcp ALLOW IN Anywhere # SSH");
        assert_eq!(rows[2].split_whitespace().collect::<Vec<_>>().join(" "), "[ 3] 22/tcp (v6) ALLOW IN Anywhere (v6) # SSH");
        assert!(rows[1].contains("Anywhere on tailscale0"));
        // Settings deletes both rows of a rule, the highest number first; the other rule stays.
        f.delete_row(3).unwrap();
        assert!(f.script().contains("meta nfproto ipv4 tcp dport 22 accept"));
        f.delete_row(1).unwrap();
        assert_eq!((f.rules.len(), f.rules[0].iface.as_str()), (1, "tailscale0"));
        assert!(f.delete_row(9).is_err() && f.delete_row(0).is_err());
        f.on = false;
        assert_eq!(f.status("numbered"), "Status: inactive\n");
        assert!(!f.script().contains("chain"), "off takes the table away");
    }

    #[test]
    fn a_new_system_is_closed_but_for_hearth_link() {
        let f = Firewall { on: true, deny: true, rules: fresh() };
        let s = f.script();
        assert!(s.contains("policy drop") && s.contains("ip saddr 192.168.0.0/16 udp dport 47740-47741 accept") && s.contains("ip6 saddr fe80::/10 udp dport 47740-47741 accept"));
        assert!(!s.contains("dport 22"));
        assert_eq!(parse_rules(&json!({"rules": f.rules.iter().map(Rule::json).collect::<Vec<_>>()}).to_string()).unwrap(), f.rules);
        assert!(parse_rules("{\"rules\": [{\"allow\": true, \"from\": \"\", \"port\": \"1; accept\", \"proto\": \"\", \"on\": \"\"}]}").is_none());
    }
}
