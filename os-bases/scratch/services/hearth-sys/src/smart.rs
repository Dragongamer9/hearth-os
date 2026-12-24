//! A drive's own word on its health (SMART), read with smartctl and never changed. Read when somebody looks (Disks, Settings),
//! kept for 10 minutes, and a disk that's asleep isn't woken for it.

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attribute {
    pub id: u8,
    pub name: String,
    pub flags: u16,
    pub value: i32,
    pub worst: i32,
    pub threshold: i32,
    pub pretty: i64,
    /// 1 nothing special, 2 milliseconds, 3 sectors, 4 millikelvin (udisks' numbers)
    pub unit: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub nvme: bool,
    pub supported: bool,
    pub enabled: bool,
    /// When it was read (seconds since 1970); 0: never.
    pub updated: u64,
    pub failing: bool,
    pub kelvin: f64,
    pub hours: u64,
    pub bad_sectors: i64,
    pub failing_attributes: i32,
    pub attributes: Vec<Attribute>,
    pub selftest: String,
    pub selftest_left: i32,
    pub warnings: Vec<String>,
    pub percent_used: u8,
    pub spare: u8,
    pub spare_threshold: u8,
    pub media_errors: u64,
    pub unsafe_shutdowns: u64,
    pub power_cycles: u64,
}

fn unit(id: u64, name: &str) -> i32 {
    match id {
        3 => 2,
        5 | 196 | 197 | 198 => 3,
        _ if name.to_lowercase().contains("sector") => 3,
        _ => 1,
    }
}

/// smartctl's JSON -> what udisks says.
pub fn read(j: &Value, now: u64) -> Health {
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let nvme = j["device"]["protocol"] == "NVMe";
    let log = &j["nvme_smart_health_information_log"];
    let table = j["ata_smart_attributes"]["table"].as_array().cloned().unwrap_or_default();
    let mut h = Health {
        nvme,
        supported: nvme || j["smart_support"]["available"].as_bool().unwrap_or(!table.is_empty()),
        enabled: nvme || j["smart_support"]["enabled"].as_bool().unwrap_or(!table.is_empty()),
        failing: j["smart_status"]["passed"] == false,
        kelvin: j["temperature"]["current"].as_f64().filter(|c| *c > 0.0).map(|c| c + 273.15).unwrap_or(0.0),
        hours: n(&j["power_on_time"]["hours"]),
        power_cycles: n(&j["power_cycle_count"]),
        selftest: "success".into(),
        ..Default::default()
    };
    if (nvme && log.is_object()) || (h.supported && !table.is_empty()) {
        h.updated = now;
    }
    for a in &table {
        let (id, name) = (n(&a["id"]), a["name"].as_str().unwrap_or("").to_string());
        let (value, threshold) = (a["value"].as_i64().unwrap_or(-1) as i32, a["thresh"].as_i64().unwrap_or(-1) as i32);
        let raw = a["raw"]["value"].as_i64().unwrap_or(0);
        if threshold > 0 && value > 0 && value <= threshold {
            h.failing_attributes += 1;
        }
        // Moved to spares, waiting to be, and unreadable: what tells a disk that's going.
        if matches!(id, 5 | 197 | 198) {
            h.bad_sectors = h.bad_sectors.max(raw);
        }
        h.attributes.push(Attribute { id: id as u8, flags: n(&a["flags"]["value"]) as u16, worst: a["worst"].as_i64().unwrap_or(-1) as i32, threshold, value, pretty: raw, unit: unit(id, &name), name });
    }
    if let Some(s) = j["ata_smart_data"]["self_test"]["status"].as_object() {
        let v = s.get("value").and_then(Value::as_u64).unwrap_or(0);
        h.selftest = match v >> 4 { 0 => "success", 1 => "aborted", 2 => "interrupted", 3 => "fatal", 15 => "inprogress", _ => "error_unknown" }.into();
        h.selftest_left = if v >> 4 == 15 { (v & 15) as i32 * 10 } else { 0 };
    }
    if nvme {
        let bits = n(&log["critical_warning"]);
        h.warnings = ["spare", "temperature", "degraded", "readonly", "volatile_mem", "pmr_readonly"].iter().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, w)| w.to_string()).collect();
        (h.percent_used, h.spare, h.spare_threshold) = (n(&log["percentage_used"]).min(255) as u8, n(&log["available_spare"]).min(255) as u8, n(&log["available_spare_threshold"]).min(255) as u8);
        (h.media_errors, h.unsafe_shutdowns) = (n(&log["media_errors"]), n(&log["unsafe_shutdowns"]));
        h.power_cycles = h.power_cycles.max(n(&log["power_cycles"]));
        h.hours = h.hours.max(n(&log["power_on_hours"]));
    }
    h
}

static KEPT: Mutex<BTreeMap<String, (Instant, Health)>> = Mutex::new(BTreeMap::new());

/// A disk's health ("sda"); from before when it was read in the last 10 minutes, or it's asleep now.
pub fn of(disk: &str) -> Health {
    let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner()).get(disk).cloned();
    if let Some((_, h)) = kept.as_ref().filter(|(t, _)| t.elapsed() < Duration::from_secs(600)) {
        return h.clone();
    }
    let h = look(disk).or(kept.map(|k| k.1)).unwrap_or_default();
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).insert(disk.into(), (Instant::now(), h.clone()));
    h
}

pub fn forget(disk: &str) {
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).remove(disk);
}

fn look(disk: &str) -> Option<Health> {
    let o = std::process::Command::new("/bin/timeout").args(["10", "/bin/smartctl", "--json=c", "-n", "standby", "-i", "-H", "-A", "-c", &format!("/dev/{disk}")]).output().ok()?;
    let j: Value = serde_json::from_slice(&o.stdout).ok()?;
    // (asleep: smartctl says only that)
    if j.get("device").is_none() || (j.get("smart_support").is_none() && j.get("nvme_smart_health_information_log").is_none()) {
        return None;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    Some(read(&j, now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_disk_thats_going_and_one_thats_fine() {
        let j = json!({"device": {"protocol": "ATA"}, "smart_support": {"available": true, "enabled": true}, "smart_status": {"passed": true}, "temperature": {"current": 35}, "power_on_time": {"hours": 100},
            "ata_smart_data": {"self_test": {"status": {"value": 249}}},
            "ata_smart_attributes": {"table": [{"id": 5, "name": "Reallocated_Sector_Ct", "value": 90, "worst": 90, "thresh": 36, "flags": {"value": 51}, "raw": {"value": 12}}, {"id": 1, "name": "Raw_Read_Error_Rate", "value": 5, "worst": 5, "thresh": 6, "flags": {"value": 1}, "raw": {"value": 0}}]}});
        let h = read(&j, 9);
        assert_eq!((h.updated, h.failing, h.bad_sectors, h.failing_attributes, h.hours), (9, false, 12, 1, 100));
        assert_eq!((h.selftest.as_str(), h.selftest_left, h.attributes[0].unit), ("inprogress", 90, 3));
        assert!((h.kelvin - 308.15).abs() < 0.01);
        let n = read(&json!({"device": {"protocol": "NVMe"}, "smart_status": {"passed": true}, "nvme_smart_health_information_log": {"critical_warning": 9, "available_spare": 100, "available_spare_threshold": 10, "percentage_used": 3, "power_on_hours": 7}}), 9);
        assert_eq!((n.warnings, n.percent_used, n.spare, n.hours, n.updated), (vec!["spare".to_string(), "readonly".into()], 3, 100, 7, 9));
        let none = read(&json!({"device": {"protocol": "SCSI"}}), 9);
        assert!(!none.supported && none.updated == 0, "a USB stick has none");
    }
}
