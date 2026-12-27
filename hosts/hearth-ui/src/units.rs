//! How this PC writes measurements (Settings › Region & language: LC_MEASUREMENT, else its language). The same rule as Units.qml.

fn us(measure: &str) -> bool {
    let lang = measure.split(['.', '@']).next().unwrap_or("");
    ["en_US", "en_LR", "my_MM", "es_US", "chr_US", "haw_US"].contains(&lang)
}

/// °F here (else °C).
pub fn fahrenheit() -> bool {
    us(&["LC_ALL", "LC_MEASUREMENT", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default())
}

fn write(c: f64, f: bool) -> (i64, &'static str) {
    if f { ((c * 9.0 / 5.0 + 32.0).round() as i64, "°F") } else { (c.round() as i64, "°C") }
}

/// "105 °F", from the °C every sensor gives.
pub fn temp(c: f64) -> String {
    let (n, u) = write(c, fahrenheit());
    format!("{n} {u}")
}

/// "95–113 °F".
pub fn temps(lo: f64, hi: f64) -> String {
    let f = fahrenheit();
    format!("{}–{} {}", write(lo, f).0, write(hi, f).0, write(hi, f).1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fahrenheit_where_the_region_uses_it() {
        assert!(us("en_US.UTF-8") && us("es_US") && us("en_US@x"));
        assert!(!us("en_GB.UTF-8") && !us("de_DE.UTF-8") && !us("C.UTF-8") && !us(""));
        assert_eq!(write(41.0, true), (106, "°F"));
        assert_eq!(write(41.0, false), (41, "°C"));
        assert_eq!(write(65.0, true), (149, "°F"));
    }
}
