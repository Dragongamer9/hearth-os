//! Time zones in words: "Central Time", and the time there now.

use std::sync::Mutex;

static ONE: Mutex<()> = Mutex::new(());

/// The time in a zone now: ("8:42 AM", "CST").
pub fn there(zone: &str) -> (String, String) {
    let _one = ONE.lock();
    let was = std::env::var("TZ").ok();
    unsafe extern "C" {
        fn tzset();
    }
    std::env::set_var("TZ", format!(":{zone}"));
    let (mut tm, now): (libc::tm, _) = unsafe { (std::mem::zeroed(), libc::time(std::ptr::null_mut())) };
    let short = unsafe {
        tzset();
        libc::localtime_r(&now, &mut tm);
        if tm.tm_zone.is_null() { String::new() } else { std::ffi::CStr::from_ptr(tm.tm_zone).to_string_lossy().to_string() }
    };
    match was {
        Some(w) => std::env::set_var("TZ", w),
        None => std::env::remove_var("TZ"),
    }
    unsafe { tzset() };
    let h = tm.tm_hour;
    (format!("{}:{:02} {}", (h + 11) % 12 + 1, tm.tm_min, if h < 12 { "AM" } else { "PM" }), short)
}

pub fn city(z: &str) -> String {
    match z.split_once('/') {
        Some((_, c)) => c.replace('/', " / ").replace('_', " "),
        None => z.replace('_', " "),
    }
}

/// A zone's own name where it has a well-known one, else its city.
pub fn name(zone: &str) -> String {
    let region = zone.split('/').next().unwrap_or("");
    let short = there(zone).1;
    let n = match (region, short.as_str()) {
        ("America", "EST" | "EDT") => "Eastern Time",
        ("America", "CST" | "CDT") => "Central Time",
        ("America", "MST" | "MDT") => "Mountain Time",
        ("America", "PST" | "PDT") => "Pacific Time",
        ("America", "AKST" | "AKDT") => "Alaska Time",
        ("Pacific", "HST") => "Hawaii-Aleutian Time",
        ("Europe" | "Africa" | "Arctic", "CET" | "CEST") => "Central European Time",
        ("Europe" | "Asia", "EET" | "EEST") => "Eastern European Time",
        ("Europe" | "Atlantic", "WET" | "WEST") => "Western European Time",
        ("Europe", "GMT" | "BST") => "British Time",
        ("Europe", "MSK") => "Moscow Time",
        ("Asia", "IST") if zone.ends_with("Kolkata") => "India Time",
        ("Asia", "JST") => "Japan Time",
        ("Asia", "KST") => "Korean Time",
        ("Asia", "CST") => "China Time",
        ("Australia", "AEST" | "AEDT") => "Australian Eastern Time",
        ("Australia", "AWST") => "Australian Western Time",
        ("Australia", "ACST" | "ACDT") => "Australian Central Time",
        ("Pacific", "NZST" | "NZDT") => "New Zealand Time",
        _ if zone == "UTC" => "UTC",
        _ => return city(zone),
    };
    n.into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn zones_in_words() {
        assert_eq!(super::name("America/Chicago"), "Central Time");
        assert_eq!(super::name("Asia/Tokyo"), "Japan Time");
        assert_eq!(super::city("America/Argentina/Buenos_Aires"), "Argentina / Buenos Aires");
        assert!(super::there("Asia/Tokyo").0.ends_with('M'));
    }
}
