//! HTTPS on the Hearth network (the owner, Dec 10, 2026: "Hearth makes the certificate"; docs/TAILSCALE-MOVE.md,
//! "HTTPS on the Hearth network"). Bitwarden's apps only talk https, and Tailscale used to hand out the certificate;
//! now your own Hearth certificate authority (CA) does, for your own devices' `.hearth` names only.
//!
//! - **One CA per person**, made once, on the first of your devices that needs a certificate (the PC that serves
//!   Vaultwarden, usually). Its private key stays on that device only (`cert/ca.key`, 0600, in Hearth Link's own
//!   folder, which is 0700) and never leaves it: not over Hearth Link, not into a log, a note or a repo. Its
//!   certificate (public) is handed to each of your devices that asks (`net.cert.ca`), so each can trust it.
//! - **It can only vouch for Hearth names**: the CA certificate carries name constraints, so even a CA key that
//!   somehow got out could sign nothing but `*.hearth` names and 10.77.0.0/16 addresses, never a real website.
//! - **Each PC's own certificate** (`cert/tls.pem`, 0600: its certificate, the CA's, then its key) is for its own
//!   `<pc>.hearth` name and its 10.77 address, nothing else, for 30 days, renewed by itself when 10 are left (or
//!   sooner when its name or address changed). The PC makes its own key; only a signing request (public) goes to
//!   the CA's device over Hearth Link, and only between your own devices (Mine). The CA's device works out the names
//!   itself, from who is asking (the connection's key), and refuses any other name.
//! - **Trusting it**: `net.cert.trust.script` gives Settings a short root script (the admin password once, polkit's
//!   own box, the same way as the network's setup) that puts the CA into the system's trust store
//!   (/usr/local/share/ca-certificates/hearth, then update-ca-certificates). Whether this device trusts it is looked
//!   up in the system's bundle each time it's asked, never remembered. For a phone: `net.cert.ca.save` puts the
//!   CA's certificate in Downloads, with the steps to install it.
//! - **If the CA's device is gone for good** (wiped, sold): `net.cert.issue {"make": true}` on another PC makes a
//!   new CA there; each device then trusts the new one once.
//!
//! From the UI: net.cert.status, net.cert.issue {make?}, net.cert.trust.script, net.cert.ca.save.
//! From your other devices (Mine only): net.cert.ca, net.cert.sign {csr}.

use crate::node::Node;
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, CidrSubnet, DistinguishedName, DnType, ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, KeyPair,
    KeyUsagePurpose, NameConstraints, SanType, SerialNumber,
};
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How long a PC's certificate lasts, and how many days before the end it's renewed.
pub const LEAF_DAYS: i64 = 30;
pub const RENEW_DAYS: i64 = 10;
/// How long the CA itself lasts.
pub const CA_DAYS: i64 = 3650;
const DAY: i64 = 86_400;
/// The system's bundle of trusted CAs (Debian's update-ca-certificates writes it); $HEARTH_CA_BUNDLE for tests.
pub const BUNDLE: &str = "/etc/ssl/certs/ca-certificates.crt";
/// Where the trust script puts the CA (update-ca-certificates reads every .crt under /usr/local/share/ca-certificates).
pub const TRUST_DIR: &str = "/usr/local/share/ca-certificates/hearth";
const END: &str = "HEARTH_CA_END_OF_FILE";

pub fn now() -> i64 {
    (crate::now_ms() / 1000) as i64
}

fn at(secs: i64) -> Result<time::OffsetDateTime, String> {
    time::OffsetDateTime::from_unix_timestamp(secs).map_err(|e| format!("a time that can't be used ({e})"))
}

fn serial() -> SerialNumber {
    let mut b = crate::random_bytes::<16>();
    // A positive number that doesn't start with a zero byte.
    b[0] = (b[0] & 0x7f) | 0x40;
    SerialNumber::from(b.to_vec())
}

/// PEM text with plain line ends.
fn lf(s: String) -> String {
    s.replace("\r\n", "\n")
}

fn plain(e: rcgen::Error) -> String {
    format!("the certificate couldn't be made ({e})")
}

/// A new CA: its certificate and its private key (PEM), good from an hour ago for CA_DAYS. `label` goes in its name
/// so people can tell it's theirs ("Hearth certificate authority (Chris's PC)").
pub fn make_ca(label: &str, now: i64) -> Result<(String, String), String> {
    let key = KeyPair::generate().map_err(plain)?;
    let mut p = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    let label: String = label.chars().filter(|c| c.is_ascii_alphanumeric() || " '-.".contains(*c)).take(40).collect();
    dn.push(DnType::CommonName, format!("Hearth certificate authority ({})", if label.trim().is_empty() { "your devices" } else { label.trim() }));
    dn.push(DnType::OrganizationName, "Hearth");
    p.distinguished_name = dn;
    p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign, KeyUsagePurpose::DigitalSignature];
    // Only Hearth's own names and addresses, ever.
    p.name_constraints = Some(NameConstraints {
        permitted_subtrees: vec![GeneralSubtree::DnsName("hearth".into()), GeneralSubtree::IpAddress(CidrSubnet::V4([10, 77, 0, 0], [255, 255, 0, 0]))],
        excluded_subtrees: vec![],
    });
    p.not_before = at(now - 3600)?;
    p.not_after = at(now + CA_DAYS * DAY)?;
    p.serial_number = Some(serial());
    let cert = p.self_signed(&key).map_err(plain)?;
    Ok((lf(cert.pem()), lf(key.serialize_pem())))
}

/// This PC's own key and its signing request (PEM) for exactly `host` and `ip`. The key never leaves this PC.
pub fn make_request(host: &str, ip: Ipv4Addr) -> Result<(String, String), String> {
    let key = KeyPair::generate().map_err(plain)?;
    let mut p = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, host);
    p.distinguished_name = dn;
    p.subject_alt_names = vec![SanType::DnsName(host.try_into().map_err(plain)?), SanType::IpAddress(IpAddr::V4(ip))];
    let csr = p.serialize_request(&key).map_err(plain)?;
    Ok((lf(csr.pem().map_err(plain)?), lf(key.serialize_pem())))
}

/// The names a request asks for must be exactly that device's own: its `.hearth` name and its 10.77 address.
pub fn check_names(dns: &[String], ips: &[IpAddr], host: &str, ip: Ipv4Addr) -> Result<(), String> {
    for d in dns {
        if !d.eq_ignore_ascii_case(host) {
            return Err(format!("That device asked for a name that isn't its own ({d}; its own is {host}), so it wasn't signed"));
        }
    }
    for a in ips {
        if *a != IpAddr::V4(ip) {
            return Err(format!("That device asked for an address that isn't its own ({a}; its own is {ip}), so it wasn't signed"));
        }
    }
    if dns.is_empty() {
        return Err("That request has no name in it, so it wasn't signed".into());
    }
    Ok(())
}

/// Signs a device's request with the CA: only for `host` and `ip` (what this CA's device knows that device as), for
/// LEAF_DAYS, as a server certificate. Whatever else the request says is not copied.
pub fn sign(csr_pem: &str, host: &str, ip: Ipv4Addr, ca_pem: &str, ca_key_pem: &str, now: i64) -> Result<String, String> {
    if !host.ends_with(".hearth") || host.len() > 60 {
        return Err(format!("{host} isn't a Hearth name"));
    }
    let mut csr = CertificateSigningRequestParams::from_pem(csr_pem).map_err(|e| format!("That signing request couldn't be read ({e})"))?;
    let mut dns = Vec::new();
    let mut ips = Vec::new();
    for s in &csr.params.subject_alt_names {
        match s {
            SanType::DnsName(d) => dns.push(d.as_str().to_string()),
            SanType::IpAddress(a) => ips.push(*a),
            _ => return Err("That request asks for something other than a name and an address, so it wasn't signed".into()),
        }
    }
    check_names(&dns, &ips, host, ip)?;
    let ca_key = KeyPair::from_pem(ca_key_pem).map_err(|e| format!("Your certificate authority's key couldn't be read ({e})"))?;
    let issuer = CertificateParams::from_ca_cert_pem(ca_pem).map_err(|e| format!("Your certificate authority couldn't be read ({e})"))?.self_signed(&ca_key).map_err(plain)?;
    let mut p = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, host);
    p.distinguished_name = dn;
    p.subject_alt_names = vec![SanType::DnsName(host.try_into().map_err(plain)?), SanType::IpAddress(IpAddr::V4(ip))];
    p.is_ca = IsCa::ExplicitNoCa;
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    p.use_authority_key_identifier_extension = true;
    p.not_before = at(now - 3600)?;
    p.not_after = at(now + LEAF_DAYS * DAY)?;
    p.serial_number = Some(serial());
    csr.params = p;
    Ok(lf(csr.signed_by(&issuer, &ca_key).map_err(plain)?.pem()))
}

/// What a certificate says (the first one in `pem`).
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub not_before: i64,
    pub not_after: i64,
    pub dns: Vec<String>,
    pub ips: Vec<String>,
    pub ca: bool,
    /// A short id for it (the start of its BLAKE3 hash), for file names and telling two apart; not a secret.
    pub id: String,
}

fn der_of(pem: &str) -> Result<Vec<u8>, String> {
    let (_, p) = x509_parser::pem::parse_x509_pem(pem.as_bytes()).map_err(|_| "It isn't a certificate".to_string())?;
    if p.label != "CERTIFICATE" {
        return Err("It isn't a certificate".into());
    }
    Ok(p.contents)
}

pub fn info(pem: &str) -> Result<Info, String> {
    use x509_parser::extensions::GeneralName;
    let der = der_of(pem)?;
    let (_, c) = x509_parser::parse_x509_certificate(&der).map_err(|_| "The certificate couldn't be read".to_string())?;
    let mut dns = Vec::new();
    let mut ips = Vec::new();
    if let Ok(Some(san)) = c.subject_alternative_name() {
        for g in &san.value.general_names {
            match g {
                GeneralName::DNSName(d) => dns.push(d.to_string()),
                GeneralName::IPAddress(b) if b.len() == 4 => ips.push(Ipv4Addr::new(b[0], b[1], b[2], b[3]).to_string()),
                _ => {}
            }
        }
    }
    Ok(Info { not_before: c.validity().not_before.timestamp(), not_after: c.validity().not_after.timestamp(), dns, ips, ca: c.is_ca(), id: crate::hex(&blake3::hash(&der).as_bytes()[..6]) })
}

/// The leaf was signed by this CA (its signature checks with the CA's key and it names the CA as its issuer).
pub fn chains(leaf_pem: &str, ca_pem: &str) -> bool {
    let (Ok(l), Ok(c)) = (der_of(leaf_pem), der_of(ca_pem)) else { return false };
    let (Ok((_, leaf)), Ok((_, ca))) = (x509_parser::parse_x509_certificate(&l), x509_parser::parse_x509_certificate(&c)) else { return false };
    leaf.issuer().as_raw() == ca.subject().as_raw() && leaf.verify_signature(Some(ca.public_key())).is_ok()
}

/// The private key belongs to this certificate.
pub fn key_matches(cert_pem: &str, key_pem: &str) -> bool {
    let (Ok(d), Ok(k)) = (der_of(cert_pem), KeyPair::from_pem(key_pem)) else { return false };
    let Ok((_, c)) = x509_parser::parse_x509_certificate(&d) else { return false };
    c.public_key().raw == k.public_key_der().as_slice()
}

/// Why this PC's certificate needs making again now, or None when it's good: missing, not from this CA, for other
/// names, or RENEW_DAYS or fewer left.
pub fn renew_why(leaf: Option<&Info>, from_ca: bool, host: &str, ip: Ipv4Addr, now: i64) -> Option<&'static str> {
    let Some(l) = leaf else { return Some("none yet") };
    if !from_ca {
        return Some("not from your certificate authority");
    }
    if l.dns != [host.to_string()] || l.ips != [ip.to_string()] {
        return Some("this PC's name or address changed");
    }
    if l.not_after - now <= RENEW_DAYS * DAY {
        return Some(if l.not_after <= now { "it ran out" } else { "it's due" });
    }
    None
}

/// Only what a PEM certificate is made of (so it can go into a script as it is).
pub fn pem_ok(pem: &str) -> bool {
    pem.starts_with("-----BEGIN CERTIFICATE-----\n")
        && pem.trim_end().ends_with("-----END CERTIFICATE-----")
        && pem.lines().all(|l| l.starts_with("-----BEGIN CERTIFICATE-----") || l.starts_with("-----END CERTIFICATE-----") || l.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c)))
        && pem.matches("-----BEGIN").count() == 1
}

/// The root script that makes this device trust the CA: its certificate in TRUST_DIR (any older Hearth CA there taken
/// away), then the system's bundle made again. Nothing that starting the PC needs is touched.
pub fn trust_script(ca_pem: &str, id: &str) -> Result<String, String> {
    if !pem_ok(ca_pem) || id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Your certificate authority's certificate looks wrong, so it wasn't trusted".into());
    }
    let f = format!("{TRUST_DIR}/hearth-{id}.crt");
    Ok(format!(
        "set -eu\numask 022\n\
         command -v update-ca-certificates >/dev/null 2>&1 || {{ echo 'this system has no update-ca-certificates (the ca-certificates package)' >&2; exit 3; }}\n\
         mkdir -p '{TRUST_DIR}'\n\
         cat > '{f}.new' <<'{END}'\n{pem}{END}\n\
         chmod 644 '{f}.new'\n\
         mv -f '{f}.new' '{f}'\n\
         find '{TRUST_DIR}' -maxdepth 1 -name 'hearth-*.crt' ! -name 'hearth-{id}.crt' -delete\n\
         update-ca-certificates >/dev/null 2>&1 || {{ echo 'update-ca-certificates did not work' >&2; exit 1; }}\n\
         echo hearth-ca: trusted\n",
        pem = if ca_pem.ends_with('\n') { ca_pem.to_string() } else { format!("{ca_pem}\n") }
    ))
}

/// The root script that stops trusting it.
pub fn untrust_script() -> String {
    format!("set -u\nrm -rf '{TRUST_DIR}'\nupdate-ca-certificates --fresh >/dev/null 2>&1 || true\necho hearth-ca: not trusted\n")
}

/// The CA is in the system's bundle (whitespace aside).
pub fn trusted_in(bundle: &str, ca_pem: &str) -> bool {
    let body: String = ca_pem.lines().filter(|l| !l.starts_with("-----")).collect::<Vec<_>>().concat();
    if body.len() < 100 {
        return false;
    }
    let all: String = bundle.chars().filter(|c| !c.is_whitespace()).collect();
    all.contains(&body)
}

/// Writes a file only this user can read, all at once (temporary file, written out, renamed in place).
pub fn write_private(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let dir = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    let tmp = dir.join(format!(".{}.tmp", path.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
    let _ = std::fs::remove_file(&tmp);
    {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// The files in Hearth Link's folder.
pub struct Files {
    pub dir: PathBuf,
}

impl Files {
    pub fn new(link_dir: &Path) -> Files {
        Files { dir: link_dir.join("cert") }
    }
    pub fn ca_key(&self) -> PathBuf {
        self.dir.join("ca.key")
    }
    pub fn ca_pem(&self) -> PathBuf {
        self.dir.join("ca.pem")
    }
    /// Which of your devices holds the CA's key ({"id", "name"}).
    pub fn ca_json(&self) -> PathBuf {
        self.dir.join("ca.json")
    }
    /// This PC's certificate, the CA's, then its key (0600): what an https server here loads.
    pub fn tls(&self) -> PathBuf {
        self.dir.join("tls.pem")
    }
    fn read(p: &Path) -> Option<String> {
        std::fs::read_to_string(p).ok().filter(|t| !t.trim().is_empty())
    }
    pub fn ca(&self) -> Option<String> {
        Self::read(&self.ca_pem()).filter(|p| info(p).map(|i| i.ca).unwrap_or(false))
    }
    /// The CA's key is here, and it's this CA's.
    pub fn holder(&self) -> bool {
        match (self.ca(), Self::read(&self.ca_key())) {
            (Some(c), Some(k)) => key_matches(&c, &k),
            _ => false,
        }
    }
    pub fn leaf(&self) -> Option<String> {
        Self::read(&self.tls())
    }
}

/// The parts of tls.pem: this PC's certificate and its key.
pub fn split_bundle(text: &str) -> (Option<String>, Option<String>) {
    let mut cert = None;
    let mut key = None;
    let mut cur = String::new();
    for l in text.lines() {
        cur.push_str(l);
        cur.push('\n');
        if l.starts_with("-----END ") {
            if l.contains("PRIVATE KEY") {
                key.get_or_insert(cur.clone());
            } else if l.contains("CERTIFICATE") {
                cert.get_or_insert(cur.clone());
            }
            cur.clear();
        }
    }
    (cert, key)
}

impl Node {
    fn cert_files(&self) -> Files {
        Files::new(&self.dir)
    }

    /// This device's own .hearth name, as every one of your devices works it out.
    pub fn cert_host(&self) -> String {
        self.net_hosts().into_iter().find(|(id, _)| *id == self.me).map(|(_, h)| format!("{h}.hearth")).unwrap_or_default()
    }

    fn cert_holder_name(&self, f: &Files) -> (String, String) {
        if f.holder() {
            return (self.me.clone(), self.name());
        }
        let v: Value = std::fs::read_to_string(f.ca_json()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let id = v["id"].as_str().unwrap_or("").to_string();
        let name = crate::lock(&self.peers).get(&id).map(|p| p.name.clone()).unwrap_or_else(|| v["name"].as_str().unwrap_or("").to_string());
        (id, name)
    }

    /// For Settings and the server apps: everything looked up now (red flag 18).
    pub fn cert_status(&self) -> Value {
        let f = self.cert_files();
        let host = self.cert_host();
        let ip = self.net_addr();
        let t = now();
        let ca = f.ca();
        let ca_info = ca.as_deref().and_then(|c| info(c).ok());
        let (holder_id, holder) = self.cert_holder_name(&f);
        let bundle_path = std::env::var("HEARTH_CA_BUNDLE").unwrap_or_else(|_| BUNDLE.into());
        let trusted = match (&ca, std::fs::read_to_string(&bundle_path)) {
            (Some(c), Ok(b)) => json!(trusted_in(&b, c)),
            (Some(_), Err(_)) => json!(false),
            _ => Value::Null,
        };
        let text = f.leaf();
        let (leaf_pem, key_pem) = text.as_deref().map(split_bundle).unwrap_or((None, None));
        let leaf = leaf_pem.as_deref().and_then(|l| info(l).ok());
        let from_ca = match (&leaf_pem, &ca) {
            (Some(l), Some(c)) => chains(l, c),
            _ => false,
        };
        let key_ok = matches!((&leaf_pem, &key_pem), (Some(l), Some(k)) if key_matches(l, k));
        let why = if leaf.is_some() && !key_ok { Some("its key is missing") } else { renew_why(leaf.as_ref(), from_ca, &host, ip, t) };
        let cert = match &leaf {
            Some(l) => json!({"there": true, "names": l.dns, "ips": l.ips, "notAfter": l.not_after, "daysLeft": (l.not_after - t).div_euclid(DAY),
                              "valid": from_ca && key_ok && l.not_before <= t && t < l.not_after && why != Some("this PC's name or address changed"),
                              "renewDue": why.is_some(), "why": why.unwrap_or(""), "file": f.tls().to_string_lossy()}),
            None => json!({"there": false, "valid": false, "renewDue": false, "why": ""}),
        };
        json!({
            "host": host, "address": ip.to_string(),
            "ca": {"known": ca.is_some(), "here": f.holder(), "holderId": holder_id, "holder": holder,
                   "id": ca_info.as_ref().map(|i| i.id.clone()).unwrap_or_default(), "notAfter": ca_info.as_ref().map(|i| i.not_after).unwrap_or(0)},
            "trusted": trusted, "cert": cert, "lifetimeDays": LEAF_DAYS, "renewDays": RENEW_DAYS,
        })
    }

    /// Asks each of your own devices for the CA (6 seconds each, all at once): (its certificate and the device that
    /// holds its key, if any said), and whether every one of them answered.
    async fn cert_ask_devices(self: &Arc<Self>) -> (Option<(String, String)>, bool) {
        let ids: Vec<String> = crate::lock(&self.peers).mine().map(|p| p.id.clone()).collect();
        let asks: Vec<_> = ids
            .into_iter()
            .map(|id| {
                let me = self.clone();
                tokio::spawn(async move { (id.clone(), tokio::time::timeout(Duration::from_secs(6), me.request(&id, &json!({"op": "net.cert.ca"}))).await) })
            })
            .collect();
        let mut all = true;
        let mut found: Option<(String, String)> = None;
        for h in asks {
            match h.await {
                Ok((id, Ok(Ok(v)))) => {
                    if let Some(pem) = v["pem"].as_str().filter(|p| info(p).map(|i| i.ca).unwrap_or(false)) {
                        let holder = if v["holder"].as_bool() == Some(true) { id.clone() } else { v["holderId"].as_str().unwrap_or("").to_string() };
                        // The holder's own answer wins over a copy's.
                        if found.is_none() || v["holder"].as_bool() == Some(true) {
                            found = Some((pem.to_string(), holder));
                        }
                    }
                }
                _ => all = false,
            }
        }
        (found, all)
    }

    fn cert_remember_ca(&self, pem: &str, holder: &str) -> Result<(), String> {
        let f = self.cert_files();
        if f.ca().as_deref() != Some(pem) {
            // A CA key here that isn't this CA's is kept aside, never deleted.
            if f.ca_key().exists() && !f.holder() {
                let _ = std::fs::rename(f.ca_key(), f.dir.join(format!("ca.key.old-{}", now())));
            }
            write_private(&f.ca_pem(), pem)?;
        }
        let name = crate::lock(&self.peers).get(holder).map(|p| p.name.clone()).unwrap_or_default();
        write_private(&f.ca_json(), &json!({"id": holder, "name": name}).to_string())
    }

    /// The CA's certificate here (asked from your devices when this one doesn't have it yet); None when none of your
    /// devices has one.
    pub async fn cert_ca(self: &Arc<Self>) -> Result<Option<String>, String> {
        let f = self.cert_files();
        if let Some(c) = f.ca() {
            return Ok(Some(c));
        }
        let (found, _) = self.cert_ask_devices().await;
        match found {
            Some((pem, holder)) => {
                self.cert_remember_ca(&pem, &holder)?;
                Ok(Some(pem))
            }
            None => Ok(None),
        }
    }

    /// Makes (or renews) this PC's certificate now. `make`: when none of your devices has a CA yet (or the one that
    /// had it is gone for good), make it here.
    pub async fn cert_issue(self: &Arc<Self>, make: bool) -> Result<Value, String> {
        let host = self.cert_host();
        let ip = self.net_addr();
        if host.is_empty() {
            return Err("This PC has no .hearth name yet".into());
        }
        let f = self.cert_files();
        if !f.holder() {
            let (found, all) = self.cert_ask_devices().await;
            match found {
                // One of yours has it: that one (unless you asked for a new one because its device is gone).
                Some((pem, holder)) if !make || crate::lock(&self.peers).is_mine(&holder) => self.cert_remember_ca(&pem, &holder)?,
                _ if make || all => {
                    // None of your devices has one (all of them answered), or you asked for a new one here.
                    let (ca, key) = make_ca(&self.name(), now())?;
                    write_private(&f.ca_key(), &key)?;
                    write_private(&f.ca_pem(), &ca)?;
                    write_private(&f.ca_json(), &json!({"id": self.me, "name": self.name()}).to_string())?;
                    eprintln!("hearth-link: certificates: made your Hearth certificate authority on this device");
                }
                _ => {
                    return Err("Some of your devices didn't answer, so Hearth can't tell whether one of them already has your certificate authority. Wake them (Your devices), then try again".into());
                }
            }
        }
        let ca = f.ca().ok_or("Your certificate authority couldn't be read")?;
        let (csr, key) = make_request(&host, ip)?;
        let leaf = if f.holder() {
            let ca_key = std::fs::read_to_string(f.ca_key()).map_err(|e| format!("Your certificate authority's key couldn't be read ({e})"))?;
            sign(&csr, &host, ip, &ca, &ca_key, now())?
        } else {
            let (holder, name) = self.cert_holder_name(&f);
            let who = if name.is_empty() { "the device that has it".to_string() } else { name };
            if holder.is_empty() || !crate::lock(&self.peers).is_mine(&holder) {
                return Err(format!("Your certificate authority is on {who}, which isn't one of your devices here any more. Make a new one on this PC (Settings › Hearth network)"));
            }
            let v = tokio::time::timeout(Duration::from_secs(20), self.request(&holder, &json!({"op": "net.cert.sign", "csr": csr})))
                .await
                .map_err(|_| format!("Your certificate authority is on {who}, which didn't answer. Wake it, then try again"))?
                .map_err(|e| format!("{who} didn't sign it: {e}"))?;
            let got = v["cert"].as_str().ok_or_else(|| format!("{who} didn't sign it"))?.to_string();
            if let Some(c) = v["ca"].as_str().filter(|c| *c != ca && info(c).map(|i| i.ca).unwrap_or(false)) {
                self.cert_remember_ca(c, &holder)?;
            }
            got
        };
        let ca = f.ca().ok_or("Your certificate authority couldn't be read")?;
        // Checked here too before it's used: from this CA, for exactly this PC's names.
        let li = info(&leaf)?;
        if !chains(&leaf, &ca) || li.dns != [host.clone()] || li.ips != [ip.to_string()] {
            return Err("The certificate that came back isn't right for this PC, so it wasn't used".into());
        }
        write_private(&f.tls(), &format!("{leaf}{ca}{key}"))?;
        eprintln!("hearth-link: certificates: this PC's certificate for {host} is good for {LEAF_DAYS} days");
        Ok(self.cert_status())
    }

    /// Renews this PC's certificate by itself (only on a PC that has one: one that serves https): a few minutes
    /// after start, then every 6 hours, when it's due or its name or address changed. Failing only means trying
    /// again next time (the old one stays until it runs out).
    pub fn cert_boot(self: &Arc<Self>) {
        let n = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(150)).await;
            loop {
                let st = n.cert_status();
                if st["cert"]["there"].as_bool() == Some(true) && st["cert"]["renewDue"].as_bool() == Some(true) {
                    match n.cert_issue(false).await {
                        Ok(_) => {}
                        Err(e) => eprintln!("hearth-link: certificates: renewing didn't work yet: {e}"),
                    }
                }
                tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
            }
        });
    }

    /// What one of your own devices may ask (net_answer has checked it's yours).
    pub(crate) async fn cert_answer(self: &Arc<Self>, peer: &str, op: &str, req: &Value) -> Result<Value, String> {
        let f = self.cert_files();
        match op {
            "net.cert.ca" => {
                let (holder_id, _) = self.cert_holder_name(&f);
                Ok(json!({"pem": f.ca(), "holder": f.holder(), "holderId": holder_id}))
            }
            "net.cert.sign" => {
                if !f.holder() {
                    return Err("This device doesn't have your certificate authority".into());
                }
                let csr = req["csr"].as_str().ok_or("No signing request")?;
                if csr.len() > 8192 {
                    return Err("That signing request is too big".into());
                }
                // Its names as this device knows it (never what it says it is).
                let host = self.net_hosts().into_iter().find(|(id, _)| id == peer).map(|(_, h)| format!("{h}.hearth")).ok_or("That device isn't one of yours")?;
                let ip = crate::net::addr_of_id(peer);
                let ca = f.ca().ok_or("Your certificate authority couldn't be read")?;
                let key = std::fs::read_to_string(f.ca_key()).map_err(|e| format!("Your certificate authority's key couldn't be read ({e})"))?;
                let leaf = sign(csr, &host, ip, &ca, &key, now()).map_err(|e| {
                    eprintln!("hearth-link: certificates: refused to sign for {}: {e}", peer.get(..8).unwrap_or(peer));
                    e
                })?;
                Ok(json!({"cert": leaf, "ca": ca}))
            }
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    pub(crate) async fn cert_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "net.cert.status" => Ok(self.cert_status()),
            "net.cert.issue" => self.cert_issue(a["make"].as_bool() == Some(true)).await,
            "net.cert.trust.script" => {
                let ca = self.cert_ca().await?.ok_or("None of your devices has a certificate authority yet: it's made the first time one of them serves https (Settings › Hearth network › Make it now)")?;
                let id = info(&ca)?.id;
                Ok(json!({"run": ["pkexec", "/bin/bash", "-s"], "script": trust_script(&ca, &id)?, "remove": untrust_script(), "status": self.cert_status()}))
            }
            "net.cert.ca.save" => {
                let ca = self.cert_ca().await?.ok_or("None of your devices has a certificate authority yet")?;
                let dir = hearth_core::paths::home().join("Downloads");
                let p = dir.join("Hearth certificate authority.crt");
                std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                crate::write_atomic(&p, ca.as_bytes())?;
                Ok(json!({"file": p.to_string_lossy()}))
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "chris-pc.hearth";
    fn ip() -> Ipv4Addr {
        Ipv4Addr::new(10, 77, 12, 34)
    }
    const T: i64 = 1_800_000_000;

    #[test]
    fn a_new_ca_is_a_ca_for_ten_years_and_its_key_is_its_own() {
        let (ca, key) = make_ca("Chris's PC", T).unwrap();
        let i = info(&ca).unwrap();
        assert!(i.ca);
        assert_eq!(i.not_after - T, CA_DAYS * DAY);
        assert!(key.contains("PRIVATE KEY"));
        assert!(key_matches(&ca, &key));
        let (_, other) = make_ca("x", T).unwrap();
        assert!(!key_matches(&ca, &other));
        assert!(pem_ok(&ca));
    }

    #[test]
    fn a_pcs_certificate_has_exactly_its_own_names_and_lasts_thirty_days() {
        let (ca, ca_key) = make_ca("Chris's PC", T).unwrap();
        let (csr, key) = make_request(HOST, ip()).unwrap();
        let leaf = sign(&csr, HOST, ip(), &ca, &ca_key, T).unwrap();
        let i = info(&leaf).unwrap();
        assert!(!i.ca);
        assert_eq!(i.dns, vec![HOST.to_string()]);
        assert_eq!(i.ips, vec!["10.77.12.34".to_string()]);
        assert_eq!(i.not_after - T, LEAF_DAYS * DAY);
        assert!(i.not_before < T);
        assert!(chains(&leaf, &ca));
        assert!(key_matches(&leaf, &key));
        // Not from another CA.
        let (other, _) = make_ca("someone else", T).unwrap();
        assert!(!chains(&leaf, &other));
    }

    #[test]
    fn names_that_arent_the_devices_own_are_refused() {
        let (ca, ca_key) = make_ca("Chris's PC", T).unwrap();
        // It asks for another PC's name, or another address: the CA's device knows it as chris-pc.
        let (csr, _) = make_request("living-room.hearth", ip()).unwrap();
        assert!(sign(&csr, HOST, ip(), &ca, &ca_key, T).unwrap_err().contains("isn't its own"));
        let (csr, _) = make_request(HOST, Ipv4Addr::new(10, 77, 1, 1)).unwrap();
        assert!(sign(&csr, HOST, ip(), &ca, &ca_key, T).unwrap_err().contains("isn't its own"));
        // Never a name outside .hearth, even for the CA's own device.
        let (csr, _) = make_request("bank.example.com", ip()).unwrap();
        assert!(sign(&csr, "bank.example.com", ip(), &ca, &ca_key, T).is_err());
        assert!(check_names(&[], &[], HOST, ip()).is_err());
        assert!(check_names(&["CHRIS-PC.hearth".into()], &[IpAddr::V4(ip())], HOST, ip()).is_ok());
        assert!(sign("not a request", HOST, ip(), &ca, &ca_key, T).is_err());
    }

    #[test]
    fn renewed_ten_days_before_the_end_or_when_its_names_change() {
        let l = Info { not_before: T, not_after: T + LEAF_DAYS * DAY, dns: vec![HOST.into()], ips: vec!["10.77.12.34".into()], ca: false, id: "x".into() };
        assert_eq!(renew_why(Some(&l), true, HOST, ip(), T), None);
        assert_eq!(renew_why(Some(&l), true, HOST, ip(), T + 19 * DAY), None);
        assert_eq!(renew_why(Some(&l), true, HOST, ip(), T + 20 * DAY), Some("it's due"));
        assert_eq!(renew_why(Some(&l), true, HOST, ip(), T + 31 * DAY), Some("it ran out"));
        assert_eq!(renew_why(Some(&l), false, HOST, ip(), T), Some("not from your certificate authority"));
        assert_eq!(renew_why(Some(&l), true, "new-name.hearth", ip(), T), Some("this PC's name or address changed"));
        assert_eq!(renew_why(Some(&l), true, HOST, Ipv4Addr::new(10, 77, 1, 1), T), Some("this PC's name or address changed"));
        assert_eq!(renew_why(None, true, HOST, ip(), T), Some("none yet"));
    }

    #[test]
    fn the_bundle_file_holds_the_certificate_the_ca_and_the_key_and_splits_back() {
        let (ca, ca_key) = make_ca("PC", T).unwrap();
        let (csr, key) = make_request(HOST, ip()).unwrap();
        let leaf = sign(&csr, HOST, ip(), &ca, &ca_key, T).unwrap();
        let (c, k) = split_bundle(&format!("{leaf}{ca}{key}"));
        assert_eq!(c.as_deref(), Some(leaf.as_str()));
        assert_eq!(k.as_deref(), Some(key.as_str()));
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("cert").join("tls.pem");
        write_private(&p, &format!("{leaf}{ca}{key}")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(p.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    }

    #[test]
    fn the_trust_script_only_takes_a_certificate_and_is_found_in_the_bundle_after() {
        let (ca, key) = make_ca("PC", T).unwrap();
        let id = info(&ca).unwrap().id;
        let s = trust_script(&ca, &id).unwrap();
        assert!(s.contains(&format!("{TRUST_DIR}/hearth-{id}.crt")));
        assert!(s.contains("update-ca-certificates"));
        assert!(!s.contains("PRIVATE"));
        // Anything else is refused (nothing can break out of the script).
        assert!(trust_script(&key, &id).is_err());
        assert!(trust_script(&format!("{ca}\nHEARTH_CA_END_OF_FILE\nrm -rf /\n"), &id).is_err());
        assert!(trust_script(&ca, "../x").is_err());
        // The bundle, wrapped differently and among others.
        let (other, _) = make_ca("other", T).unwrap();
        let rewrapped: String = ca.replace('\n', "\r\n");
        assert!(trusted_in(&format!("{other}{rewrapped}"), &ca));
        assert!(!trusted_in(&other, &ca));
        assert!(!trusted_in("", &ca));
    }

    #[test]
    fn the_trust_script_works_in_a_folder_of_its_own() {
        // Run for real, with the system's folder and update-ca-certificates swapped for a test folder and a fake.
        let (ca, _) = make_ca("PC", T).unwrap();
        let id = info(&ca).unwrap().id;
        let d = tempfile::tempdir().unwrap();
        let bin = d.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake = bin.join("update-ca-certificates");
        std::fs::write(&fake, "#!/bin/sh\necho ran >> \"$(dirname \"$0\")/ran\"\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dir = d.path().join("trust");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hearth-old.crt"), "old").unwrap();
        std::fs::write(dir.join("someone-else.crt"), "kept").unwrap();
        let script = trust_script(&ca, &id).unwrap().replace(TRUST_DIR, &dir.to_string_lossy());
        let out = std::process::Command::new("bash")
            .args(["-c", &script])
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(std::fs::read_to_string(dir.join(format!("hearth-{id}.crt"))).unwrap(), ca);
        assert!(!dir.join("hearth-old.crt").exists());
        assert!(dir.join("someone-else.crt").exists());
        assert!(bin.join("ran").exists());
    }

    #[test]
    fn openssl_agrees_the_chain_is_good_for_the_pcs_name_only() {
        // When openssl is there (CI has it): the leaf checks against the CA as a server certificate for its own
        // name and address, and the CA's name constraints keep it from vouching for anything else.
        if std::process::Command::new("openssl").arg("version").output().map(|o| !o.status.success()).unwrap_or(true) {
            eprintln!("(no openssl here: skipped)");
            return;
        }
        let t = now();
        let (ca, ca_key) = make_ca("PC", t).unwrap();
        let (csr, _) = make_request(HOST, ip()).unwrap();
        let leaf = sign(&csr, HOST, ip(), &ca, &ca_key, t).unwrap();
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("ca.pem"), &ca).unwrap();
        std::fs::write(d.path().join("leaf.pem"), &leaf).unwrap();
        let verify = |extra: &[&str]| {
            let mut a = vec!["verify", "-CAfile", "ca.pem", "-purpose", "sslserver"];
            a.extend_from_slice(extra);
            a.push("leaf.pem");
            let o = std::process::Command::new("openssl").args(&a).current_dir(d.path()).output().unwrap();
            (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
        };
        let (ok, said) = verify(&["-verify_hostname", HOST]);
        assert!(ok, "{said}");
        let (ok, said) = verify(&["-verify_ip", "10.77.12.34"]);
        assert!(ok, "{said}");
        assert!(!verify(&["-verify_hostname", "other.hearth"]).0);
        // A certificate for a real website made with this CA's key by hand (what a stolen key could try) is refused
        // by the name constraints.
        let key = KeyPair::from_pem(&ca_key).unwrap();
        let issuer = CertificateParams::from_ca_cert_pem(&ca).unwrap().self_signed(&key).unwrap();
        let mut p = CertificateParams::new(vec!["bank.example.com".to_string()]).unwrap();
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        p.not_before = at(t - 60).unwrap();
        p.not_after = at(t + DAY).unwrap();
        let k2 = KeyPair::generate().unwrap();
        let bad = p.signed_by(&k2, &issuer, &key).unwrap().pem();
        std::fs::write(d.path().join("leaf.pem"), &bad).unwrap();
        let (ok, said) = verify(&[]);
        assert!(!ok, "a name outside .hearth must be refused: {said}");
    }
}
