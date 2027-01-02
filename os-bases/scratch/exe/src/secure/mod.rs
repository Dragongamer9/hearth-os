//! What goes over the network in secret, for a program's own functions: schannel and what stands before it (`sspi.rs`), certificates (`certs.rs`), and
//! whole pages and downloads (`winhttp.rs`, `wininet.rs`, both on `http.rs`). The secret part itself is rustls'; whom to trust is the system's own
//! list (`trust.rs`), and one that isn't in order is refused, unless the program says by itself what it overlooks.
pub mod afd;
pub mod certs;
mod http;
mod keep;
mod net;
mod room;
mod sspi;
mod trust;
mod winhttp;
mod wininet;

use std::sync::{Arc, Mutex};

use rustls::{client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier}, pki_types::{CertificateDer, ServerName, UnixTime}, ClientConfig, DigitallySignedStruct, SignatureScheme};

use crate::facts::*;
use trust::{Ask, Found, Revoked, Roots};

const PARTS: [(fn(&str) -> Option<usize>, fn(&str) -> Option<crate::win::Sig>); 6] = [(keep::find, keep::sig), (sspi::find, sspi::sig), (certs::find, certs::sig), (winhttp::find, winhttp::sig), (wininet::find, wininet::sig), (afd::find, afd::sig)];
pub fn find(n: &str) -> Option<usize> { PARTS.iter().find_map(|p| p.0(n)) }
pub fn sig(n: &str) -> Option<crate::win::Sig> { PARTS.iter().find_map(|p| p.1(n)) }

fn certs_overlooked(f: u32) -> u32 { certs::overlooked(f) }

/// What's looked at, and what a program said it overlooks (CERT_TRUST_… of what may be wrong, and whether the name counts).
#[derive(Clone)]
pub struct Rules { pub roots: Option<Roots>, pub overlook: u32, pub name: bool, pub revoked: Revoked, pub by_itself: bool }
impl Default for Rules { fn default() -> Rules { Rules { roots: None, overlook: 0, name: true, revoked: Revoked::DontAsk, by_itself: false } } }
/// What was seen of who answered: kept, so that a program can look at it and be told exactly what's wrong.
#[derive(Clone, Debug, Default)]
pub struct Shown { pub certs: Vec<Vec<u8>>, pub wrong: u32, pub other_name: bool }

pub struct Watch { rules: Rules, host: String, pub shown: Mutex<Option<Shown>> }
impl std::fmt::Debug for Watch { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Watch") } }
impl ServerCertVerifier for Watch {
    fn verify_server_cert(&self, end: &CertificateDer<'_>, between: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        let between: Vec<Vec<u8>> = between.iter().map(|c| c.to_vec()).collect();
        let certs: Vec<Vec<u8>> = std::iter::once(end.to_vec()).chain(between.iter().cloned()).collect();
        // (a program that looks at it itself is given it as it came: whether it's good is its own question to us)
        if self.rules.by_itself { *self.shown.lock().unwrap() = Some(Shown { certs, wrong: 0, other_name: false }); return Ok(ServerCertVerified::assertion()) }
        let roots = self.rules.roots.clone().unwrap_or_else(trust::system);
        let Found { wrong, .. } = trust::check(&Ask { end, between: &between, roots: &roots, at: std::time::SystemTime::now(), server: true, revoked: self.rules.revoked });
        let other_name = !trust::is_for(end, &self.host);
        *self.shown.lock().unwrap() = Some(Shown { certs, wrong, other_name });
        if wrong & !self.rules.overlook == 0 && !(other_name && self.rules.name) { return Ok(ServerCertVerified::assertion()) }
        use rustls::CertificateError::*;
        Err(rustls::Error::InvalidCertificate(if wrong & CERT_TRUST_IS_REVOKED != 0 { Revoked } else if wrong & (CERT_TRUST_IS_UNTRUSTED_ROOT | CERT_TRUST_IS_PARTIAL_CHAIN) != 0 { UnknownIssuer } else if wrong & CERT_TRUST_IS_NOT_TIME_VALID != 0 { Expired } else if wrong == 0 { NotValidForName } else { BadEncoding }))
    }
    // (that who answers has the key that belongs to the certificate is always checked, whatever a program overlooks)
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, s: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> { rustls::crypto::verify_tls12_signature(m, c, s, &trust::provider().signature_verification_algorithms) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, s: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> { rustls::crypto::verify_tls13_signature(m, c, s, &trust::provider().signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { trust::provider().signature_verification_algorithms.supported_schemes() }
}

/// The beginning of a secret talk with `host`. `old` and `new`: whether TLS 1.2 and 1.3 may be used; what's older than these isn't safe and isn't here.
pub fn talk(host: &str, rules: Rules, also: Vec<Vec<u8>>, old: bool, new: bool) -> Result<(rustls::ClientConnection, Arc<Watch>), rustls::Error> {
    let host = host.trim_end_matches('.').trim_matches(['[', ']']).to_string();
    // (without a name there's nobody to ask for: it goes by none, and a check of the name fails)
    let name = ServerName::try_from(host.clone()).unwrap_or(ServerName::IpAddress(std::net::Ipv4Addr::UNSPECIFIED.into()));
    let watch = Arc::new(Watch { rules, host, shown: Mutex::new(None) });
    let which: Vec<&'static rustls::SupportedProtocolVersion> = [(new, &rustls::version::TLS13), (old, &rustls::version::TLS12)].into_iter().filter(|x| x.0).map(|x| x.1).collect();
    let mut c = ClientConfig::builder_with_provider(trust::provider()).with_protocol_versions(&which)?.dangerous().with_custom_certificate_verifier(watch.clone()).with_no_client_auth();
    c.alpn_protocols = also;
    let mut t = rustls::ClientConnection::new(Arc::new(c), name)?;
    t.set_buffer_limit(None);
    Ok((t, watch))
}

/// What an error of these parts means, for a program that shows it to somebody: in our own words.
pub fn words(e: u32) -> Option<&'static str> {
    Some(match e as i32 {
        SEC_E_UNTRUSTED_ROOT | CERT_E_UNTRUSTEDROOT => "The certificate was issued by somebody this PC doesn't trust.",
        CERT_E_CHAINING => "The certificate can't be traced back to anybody this PC trusts.",
        SEC_E_CERT_EXPIRED | CERT_E_EXPIRED => "The certificate has expired, or isn't valid yet.",
        SEC_E_WRONG_PRINCIPAL | CERT_E_CN_NO_MATCH => "The certificate is for another name than the one that was asked for.",
        SEC_E_CERT_WRONG_USAGE | CERT_E_WRONG_USAGE => "The certificate isn't meant for this use.",
        SEC_E_CERT_UNKNOWN => "Something is wrong with the certificate.",
        CRYPT_E_REVOKED => "The certificate was taken back by who issued it.",
        CRYPT_E_REVOCATION_OFFLINE => "It can't be found out whether the certificate was taken back.",
        CRYPT_E_NOT_FOUND => "The object or property wasn't found.",
        SEC_E_DECRYPT_FAILURE | TRUST_E_CERT_SIGNATURE => "The data was changed on its way, or the signature is wrong.",
        SEC_E_ALGORITHM_MISMATCH => "Both sides have no way of encrypting in common.",
        SEC_E_UNSUPPORTED_FUNCTION => "This isn't supported.",
        SEC_E_SECPKG_NOT_FOUND => "This way to sign in isn't here.",
        _ => match e {
            ERROR_WINHTTP_TIMEOUT => "The server took too long to answer.",
            ERROR_WINHTTP_INVALID_URL => "The address isn't valid.",
            ERROR_WINHTTP_UNRECOGNIZED_SCHEME => "The address begins with something that isn't known here.",
            ERROR_WINHTTP_NAME_NOT_RESOLVED => "The server's name couldn't be found.",
            ERROR_WINHTTP_CANNOT_CONNECT => "A connection with the server couldn't be made.",
            ERROR_WINHTTP_CONNECTION_ERROR => "The connection with the server ended too early.",
            ERROR_WINHTTP_SECURE_CERT_DATE_INVALID => "The server's certificate has expired, or isn't valid yet.",
            ERROR_WINHTTP_SECURE_CERT_CN_INVALID => "The server's certificate is for another name.",
            ERROR_WINHTTP_SECURE_INVALID_CA => "The server's certificate was issued by somebody this PC doesn't trust.",
            ERROR_WINHTTP_SECURE_CERT_REVOKED => "The server's certificate was taken back by who issued it.",
            ERROR_WINHTTP_SECURE_FAILURE => "The server's certificate isn't in order.",
            ERROR_WINHTTP_SECURE_CHANNEL_ERROR => "A secret connection with the server couldn't be agreed on.",
            ERROR_WINHTTP_INVALID_SERVER_RESPONSE => "The server's answer can't be understood.",
            ERROR_WINHTTP_REDIRECT_FAILED => "The server sends on to another place too many times.",
            _ => return None,
        },
    })
}
