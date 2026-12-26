//! `heif-dec IN OUT` (and `heif-convert`): a HEIC picture (an iPhone's) or an AVIF one as PNG or JPEG, the right way up. FFmpeg, which is in
//! the system anyway, decodes it; what it leaves to others is here: a phone's picture is many small ones side by side, and
//! which way up it goes is said in the file, not in the picture. No other decoder comes with this.
use crate::{Bad, R};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// What to do to the picture, in the file's order.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Turn {
    /// A quarter turn to the left, this many times.
    Left(u8),
    UpsideDown,
    Sideways,
}

fn num(b: &[u8]) -> usize {
    b.iter().fold(0, |n, x| n << 8 | *x as usize)
}

/// The boxes in a piece of the file: (kind, what's in it).
fn boxes(b: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut v = Vec::new();
    let mut at = 0;
    while at + 8 <= b.len() {
        let (mut size, mut head) = (num(&b[at..at + 4]), 8);
        if size == 1 && at + 16 <= b.len() {
            size = num(&b[at + 8..at + 16]);
            head = 16;
        } else if size == 0 {
            size = b.len() - at;
        }
        if size < head || at.checked_add(size).is_none_or(|e| e > b.len()) {
            break;
        }
        v.push((&b[at + 4..at + 8], &b[at + head..at + size]));
        at += size;
    }
    v
}

fn within<'a>(b: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
    boxes(b).into_iter().find(|(k, _)| *k == kind).map(|(_, x)| x)
}

/// How the main picture is turned (its `irot` and `imir`).
fn turns(file: &[u8]) -> Option<Vec<Turn>> {
    let meta = within(file, b"meta")?.get(4..)?;
    let pitm = within(meta, b"pitm")?;
    let main = if *pitm.first()? == 0 { num(pitm.get(4..6)?) } else { num(pitm.get(4..8)?) };
    let iprp = within(meta, b"iprp")?;
    let kinds = boxes(within(iprp, b"ipco")?);
    let mut out = Vec::new();
    for ipma in boxes(iprp).into_iter().filter(|(k, _)| *k == b"ipma").map(|(_, x)| x) {
        let (long_id, long_index) = (*ipma.first()? > 0, ipma.get(3)? & 1 == 1);
        let mut at = 8;
        let mut take = |n: usize| -> Option<usize> {
            let x = num(ipma.get(at..at + n)?);
            at += n;
            Some(x)
        };
        for _ in 0..num(ipma.get(4..8)?) {
            let id = take(if long_id { 4 } else { 2 })?;
            for _ in 0..take(1)? {
                let which = if long_index { take(2)? & 0x7fff } else { take(1)? & 0x7f };
                let Some((kind, x)) = which.checked_sub(1).and_then(|i| kinds.get(i)).filter(|_| id == main) else { continue };
                let how = x.first().copied().unwrap_or(0);
                match *kind {
                    b"irot" if how & 3 != 0 => out.push(Turn::Left(how & 3)),
                    b"imir" => out.push(if how & 1 == 0 { Turn::UpsideDown } else { Turn::Sideways }),
                    _ => {}
                }
            }
        }
    }
    Some(out)
}

/// FFmpeg's filter that makes the whole picture, from what ffprobe says of the file.
fn filter(said: &Value, turns: &[Turn]) -> Option<String> {
    let list = |k: &str| said[k].as_array().cloned().unwrap_or_default();
    let main = |x: &&Value| x["disposition"]["default"] == 1;
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let (streams, groups) = (list("streams"), list("stream_groups"));
    // The file's main picture is one of the groups of small ones, or a picture of its own (a phone adds a small preview, too).
    let whole = groups.iter().find(main).or(if streams.iter().any(|s| main(&s)) { None } else { groups.first() });
    let mut f = match whole.map(|g| &g["components"][0]) {
        Some(g) => {
            let parts = g["subcomponents"].as_array().filter(|p| !p.is_empty())?;
            let names: String = parts.iter().map(|p| format!("[0:{}]", n(&p["stream_index"]))).collect();
            let places: Vec<String> = parts.iter().map(|p| format!("{}_{}", n(&p["tile_horizontal_offset"]), n(&p["tile_vertical_offset"]))).collect();
            let stack = if parts.len() > 1 { format!("xstack=inputs={}:layout={}:fill=black,", parts.len(), places.join("|")) } else { String::new() };
            format!("{names}{stack}crop={}:{}:{}:{}:exact=1", n(&g["width"]), n(&g["height"]), n(&g["horizontal_offset"]), n(&g["vertical_offset"]))
        }
        None => format!("[0:{}]null", n(&streams.iter().find(main).or(streams.first())?["index"])),
    };
    for t in turns {
        f += match t {
            Turn::Left(1) => ",transpose=2",
            Turn::Left(2) => ",hflip,vflip",
            Turn::Left(_) => ",transpose=1",
            Turn::UpsideDown => ",vflip",
            Turn::Sideways => ",hflip",
        };
    }
    Some(f + "[out]")
}

pub fn main(args: &[String]) -> R {
    let files: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let [from, to] = files[..] else { return Err(Bad(2, "usage: heif-dec PICTURE.heic OUT.png".into())) };
    // (a name that starts with a dash, or has a colon in it, is a file all the same)
    let at = |f: &str| format!("file:{f}");
    let bytes = std::fs::read(from).map_err(|e| format!("{from}: {e}"))?;
    let turns = turns(&bytes).unwrap_or_default();
    drop(bytes);
    let o = Command::new("ffprobe").args(["-v", "error", "-of", "json", "-show_streams", "-show_stream_groups", &at(from)]).output().map_err(|e| format!("ffprobe: {e}"))?;
    let said: Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
    let last = |b: &[u8]| String::from_utf8_lossy(b).lines().last().unwrap_or("").to_string();
    let f = filter(&said, &turns).ok_or(format!("{from} isn't a picture that can be read here. {}", last(&o.stderr)))?;
    let o = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-y", "-threads", "1", "-i", &at(from), "-filter_complex", &f, "-map", "[out]", "-frames:v", "1", "-update", "1", "-q:v", "2", &at(to)])
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    if !o.status.success() || std::fs::metadata(Path::new(to)).map_or(true, |m| m.len() == 0) {
        return Err(format!("{from} couldn't be read. {}", last(&o.stderr)).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn a_box(kind: &[u8], body: &[u8]) -> Vec<u8> {
        [&(body.len() as u32 + 8).to_be_bytes()[..], kind, body].concat()
    }

    fn a_file(props: &[Vec<u8>], used: &[u8]) -> Vec<u8> {
        let pitm = a_box(b"pitm", &[0, 0, 0, 0, 0, 7]);
        // two pictures: number 3 with the first property, number 7 with `used`
        let ipma = a_box(b"ipma", &[&[0, 0, 0, 0, 0, 0, 0, 2, 0, 3, 1, 1, 0, 7, used.len() as u8][..], used].concat());
        let iprp = a_box(b"iprp", &[a_box(b"ipco", &props.concat()), ipma].concat());
        [a_box(b"ftyp", b"heic\0\0\0\0"), a_box(b"meta", &[vec![0; 4], pitm, iprp].concat())].concat()
    }

    #[test]
    fn which_way_up() {
        let props = [a_box(b"irot", &[2]), a_box(b"ispe", &[0; 12]), a_box(b"irot", &[3]), a_box(b"imir", &[1])];
        assert_eq!(turns(&a_file(&props, &[0x82, 0x83, 0x84])), Some(vec![Turn::Left(3), Turn::Sideways]));
        assert_eq!(turns(&a_file(&props, &[0x82])), Some(vec![]));
        assert_eq!(turns(&a_file(&props, &[0x82, 9])), Some(vec![]), "a number that isn't there");
        // cut off anywhere, it's no worse than not knowing
        let f = a_file(&props, &[0x82, 0x83]);
        for n in 0..f.len() {
            let _ = turns(&f[..n]);
        }
    }

    #[test]
    fn a_phones_picture_is_put_together() {
        let tile = |i: u32, x: u32, y: u32| json!({"stream_index": i, "tile_horizontal_offset": x, "tile_vertical_offset": y});
        let g = json!({"nb_tiles": 2, "width": 900, "height": 500, "horizontal_offset": 0, "vertical_offset": 0, "subcomponents": [tile(0, 0, 0), tile(1, 512, 0)]});
        let said = json!({"streams": [{"index": 0}, {"index": 1}, {"index": 2}], "stream_groups": [{"disposition": {"default": 1}, "components": [g]}]});
        assert_eq!(filter(&said, &[Turn::Left(3)]).unwrap(), "[0:0][0:1]xstack=inputs=2:layout=0_0|512_0:fill=black,crop=900:500:0:0:exact=1,transpose=1[out]");
        let one = json!({"streams": [{"index": 0, "disposition": {"default": 0}}, {"index": 1, "disposition": {"default": 1}}]});
        assert_eq!(filter(&one, &[]).unwrap(), "[0:1]null[out]");
        assert_eq!(filter(&json!({}), &[]), None);
    }
}
