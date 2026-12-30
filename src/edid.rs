//! Just enough EDID parsing for naming outputs and driving HDR.

#[derive(Debug, Clone, Default)]
pub struct EdidInfo {
    pub make: String,
    pub model: String,
    pub serial: String,
    /// Physical size in millimetres.
    pub size_mm: (u32, u32),
    pub hdr: Option<HdrStatic>,
    pub bt2020: bool,
    /// Vertical refresh range from the range-limits descriptor.
    pub vrr_range: Option<(u32, u32)>,
}

#[derive(Debug, Clone, Copy)]
pub struct HdrStatic {
    pub pq: bool,
    pub max_nits: Option<f32>,
    pub max_fall_nits: Option<f32>,
    pub min_nits: Option<f32>,
}

fn pnp_id(b0: u8, b1: u8) -> String {
    let v = ((b0 as u16) << 8) | b1 as u16;
    let c = |s: u16| (((v >> s) & 0x1f) as u8 + b'A' - 1) as char;
    [c(10), c(5), c(0)].iter().collect()
}

fn vendor_name(id: &str) -> String {
    match id {
        "MSI" => "MSI",
        "SAM" => "Samsung",
        "GSM" => "LG",
        "DEL" => "Dell",
        "AUS" => "ASUS",
        "ACR" => "Acer",
        "AOC" => "AOC",
        "BNQ" => "BenQ",
        "GBT" => "Gigabyte",
        "HWP" => "HP",
        "LEN" => "Lenovo",
        "SNY" => "Sony",
        "VSC" => "ViewSonic",
        "PHL" => "Philips",
        "AUO" => "AU Optronics",
        "BOE" => "BOE",
        "SHP" => "Sharp",
        "CMN" => "Chimei Innolux",
        _ => id,
    }
    .to_string()
}

fn descriptor_text(d: &[u8]) -> String {
    d[5..18]
        .iter()
        .take_while(|&&b| b != 0x0a)
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn parse(data: &[u8]) -> Option<EdidInfo> {
    if data.len() < 128 || data[0..8] != [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00] {
        return None;
    }
    let mut info = EdidInfo {
        make: vendor_name(&pnp_id(data[8], data[9])),
        size_mm: (data[21] as u32 * 10, data[22] as u32 * 10),
        ..Default::default()
    };
    let product = u16::from_le_bytes([data[10], data[11]]);
    let serial_num = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    for i in 0..4 {
        let d = &data[54 + i * 18..72 + i * 18];
        if d[0] == 0 && d[1] == 0 {
            match d[3] {
                0xfc => info.model = descriptor_text(d),
                0xff => info.serial = descriptor_text(d),
                0xfd => info.vrr_range = Some((d[5] as u32, d[6] as u32)),
                _ => {}
            }
        } else if i == 0 {
            // Preferred timing: more precise physical size.
            let w = d[12] as u32 | ((d[14] as u32 & 0xf0) << 4);
            let h = d[13] as u32 | ((d[14] as u32 & 0x0f) << 8);
            if w > 0 && h > 0 {
                info.size_mm = (w, h);
            }
        }
    }
    if info.model.is_empty() {
        info.model = format!("{product:04X}");
    }
    if info.serial.is_empty() && serial_num != 0 {
        info.serial = serial_num.to_string();
    }

    // CTA-861 extension blocks.
    for block in data.chunks_exact(128).skip(1) {
        if block[0] != 0x02 {
            continue;
        }
        let dtd_start = (block[2] as usize).min(127);
        let mut i = 4;
        while i < dtd_start {
            let header = block[i];
            let tag = header >> 5;
            let len = (header & 0x1f) as usize;
            let payload = &block[(i + 1).min(127)..(i + 1 + len).min(127)];
            if tag == 7 && !payload.is_empty() {
                match payload[0] {
                    // Colorimetry: bit 7 of byte 1 = BT.2020 RGB.
                    0x05 if payload.len() >= 2 => info.bt2020 = payload[1] & 0x80 != 0,
                    // HDR static metadata.
                    0x06 if payload.len() >= 3 => {
                        let lum = |cv: u8| 50.0 * 2f32.powf(cv as f32 / 32.0);
                        let max = payload.get(3).filter(|&&v| v != 0).map(|&v| lum(v));
                        let fall = payload.get(4).filter(|&&v| v != 0).map(|&v| lum(v));
                        let min = match (max, payload.get(5)) {
                            (Some(max), Some(&cv)) => Some(max * (cv as f32 / 255.0).powi(2) / 100.0),
                            _ => None,
                        };
                        info.hdr = Some(HdrStatic {
                            pq: payload[1] & 0x04 != 0,
                            max_nits: max,
                            max_fall_nits: fall,
                            min_nits: min,
                        });
                    }
                    _ => {}
                }
            }
            i += 1 + len;
        }
    }
    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_garbage() {
        assert!(parse(&[0u8; 64]).is_none());
        assert!(parse(&[0u8; 128]).is_none());
    }

    #[test]
    fn decodes_pnp() {
        // "MSI" = 0x36 0x69
        assert_eq!(pnp_id(0x36, 0x69), "MSI");
    }
}
