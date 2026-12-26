//! The type a file's name says it is, as Python's mimetypes gives it: its own table, /etc/mime.types over it, then its
//! table of common extras. (The tables are Python 3.13's; made by listing them, so the answers don't change.)
use super::path;

static TYPES: &[(&str, &str)] = &[
    (".3g2", "audio/3gpp2"), (".3gp", "audio/3gpp"), (".3gpp", "audio/3gpp"), (".3gpp2", "audio/3gpp2"), (".a", "application/octet-stream"),
    (".aac", "audio/aac"), (".adts", "audio/aac"), (".ai", "application/postscript"), (".aif", "audio/x-aiff"), (".aifc", "audio/x-aiff"),
    (".aiff", "audio/x-aiff"), (".ass", "audio/aac"), (".au", "audio/basic"), (".avi", "video/x-msvideo"), (".avif", "image/avif"),
    (".bat", "text/plain"), (".bcpio", "application/x-bcpio"), (".bin", "application/octet-stream"), (".bmp", "image/bmp"), (".c", "text/plain"),
    (".cdf", "application/x-netcdf"), (".cpio", "application/x-cpio"), (".csh", "application/x-csh"), (".css", "text/css"), (".csv", "text/csv"),
    (".dll", "application/octet-stream"), (".doc", "application/msword"), (".dot", "application/msword"), (".dvi", "application/x-dvi"),
    (".eml", "message/rfc822"), (".eps", "application/postscript"), (".etx", "text/x-setext"), (".exe", "application/octet-stream"),
    (".gif", "image/gif"), (".gtar", "application/x-gtar"), (".h", "text/plain"), (".h5", "application/x-hdf5"), (".hdf", "application/x-hdf"),
    (".heic", "image/heic"), (".heif", "image/heif"), (".htm", "text/html"), (".html", "text/html"), (".ico", "image/vnd.microsoft.icon"),
    (".ief", "image/ief"), (".jpe", "image/jpeg"), (".jpeg", "image/jpeg"), (".jpg", "image/jpeg"), (".js", "text/javascript"),
    (".json", "application/json"), (".ksh", "text/plain"), (".latex", "application/x-latex"), (".loas", "audio/aac"), (".m1v", "video/mpeg"),
    (".m3u", "application/vnd.apple.mpegurl"), (".m3u8", "application/vnd.apple.mpegurl"), (".man", "application/x-troff-man"),
    (".markdown", "text/markdown"), (".md", "text/markdown"), (".me", "application/x-troff-me"), (".mht", "message/rfc822"),
    (".mhtml", "message/rfc822"), (".mif", "application/x-mif"), (".mjs", "text/javascript"), (".mov", "video/quicktime"),
    (".movie", "video/x-sgi-movie"), (".mp2", "audio/mpeg"), (".mp3", "audio/mpeg"), (".mp4", "video/mp4"), (".mpa", "video/mpeg"),
    (".mpe", "video/mpeg"), (".mpeg", "video/mpeg"), (".mpg", "video/mpeg"), (".ms", "application/x-troff-ms"), (".n3", "text/n3"),
    (".nc", "application/x-netcdf"), (".nq", "application/n-quads"), (".nt", "application/n-triples"), (".nws", "message/rfc822"),
    (".o", "application/octet-stream"), (".obj", "application/octet-stream"), (".oda", "application/oda"), (".opus", "audio/opus"),
    (".p12", "application/x-pkcs12"), (".p7c", "application/pkcs7-mime"), (".pbm", "image/x-portable-bitmap"), (".pdf", "application/pdf"),
    (".pfx", "application/x-pkcs12"), (".pgm", "image/x-portable-graymap"), (".pl", "text/plain"), (".png", "image/png"),
    (".pnm", "image/x-portable-anymap"), (".pot", "application/vnd.ms-powerpoint"), (".ppa", "application/vnd.ms-powerpoint"),
    (".ppm", "image/x-portable-pixmap"), (".pps", "application/vnd.ms-powerpoint"), (".ppt", "application/vnd.ms-powerpoint"),
    (".ps", "application/postscript"), (".pwz", "application/vnd.ms-powerpoint"), (".py", "text/x-python"), (".pyc", "application/x-python-code"),
    (".pyo", "application/x-python-code"), (".qt", "video/quicktime"), (".ra", "audio/x-pn-realaudio"), (".ram", "application/x-pn-realaudio"),
    (".ras", "image/x-cmu-raster"), (".rdf", "application/xml"), (".rgb", "image/x-rgb"), (".roff", "application/x-troff"), (".rst", "text/x-rst"),
    (".rtf", "text/rtf"), (".rtx", "text/richtext"), (".sgm", "text/x-sgml"), (".sgml", "text/x-sgml"), (".sh", "application/x-sh"),
    (".shar", "application/x-shar"), (".snd", "audio/basic"), (".so", "application/octet-stream"), (".src", "application/x-wais-source"),
    (".srt", "text/plain"), (".sv4cpio", "application/x-sv4cpio"), (".sv4crc", "application/x-sv4crc"), (".svg", "image/svg+xml"),
    (".swf", "application/x-shockwave-flash"), (".t", "application/x-troff"), (".tar", "application/x-tar"), (".tcl", "application/x-tcl"),
    (".tex", "application/x-tex"), (".texi", "application/x-texinfo"), (".texinfo", "application/x-texinfo"), (".tif", "image/tiff"),
    (".tiff", "image/tiff"), (".tr", "application/x-troff"), (".trig", "application/trig"), (".tsv", "text/tab-separated-values"),
    (".txt", "text/plain"), (".ustar", "application/x-ustar"), (".vcf", "text/x-vcard"), (".vtt", "text/vtt"), (".wasm", "application/wasm"),
    (".wav", "audio/x-wav"), (".webm", "video/webm"), (".webmanifest", "application/manifest+json"), (".webp", "image/webp"),
    (".wiz", "application/msword"), (".wsdl", "application/xml"), (".xbm", "image/x-xbitmap"), (".xlb", "application/vnd.ms-excel"),
    (".xls", "application/vnd.ms-excel"), (".xml", "text/xml"), (".xpdl", "application/xml"), (".xpm", "image/x-xpixmap"),
    (".xsl", "application/xml"), (".xwd", "image/x-xwindowdump"), (".zip", "application/zip"),
];
static COMMON: &[(&str, &str)] = &[
    (".jpg", "image/jpg"), (".mid", "audio/midi"), (".midi", "audio/midi"), (".pct", "image/pict"), (".pic", "image/pict"), (".pict", "image/pict"),
    (".rtf", "application/rtf"), (".xul", "text/xul"),
];
static SUFFIX: &[(&str, &str)] = &[
    (".svgz", ".svg.gz"), (".taz", ".tar.gz"), (".tbz2", ".tar.bz2"), (".tgz", ".tar.gz"), (".txz", ".tar.xz"), (".tz", ".tar.gz"),
];
static ENCODING: &[(&str, &str)] = &[
    (".Z", "compress"), (".br", "br"), (".bz2", "bzip2"), (".gz", "gzip"), (".xz", "xz"),
];

static KNOWN: &[&str] = &["/etc/mime.types", "/etc/httpd/mime.types", "/etc/httpd/conf/mime.types", "/etc/apache/mime.types", "/etc/apache2/mime.types",
    "/usr/local/etc/httpd/conf/mime.types", "/usr/local/lib/netscape/mime.types", "/usr/local/etc/mime.types"];

fn known() -> &'static std::collections::HashMap<String, String> {
    static T: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut m: std::collections::HashMap<String, String> = TYPES.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        for f in KNOWN {
            let Ok(b) = std::fs::read(f) else { continue };
            for l in String::from_utf8_lossy(&b).lines() {
                let mut w = l.split_whitespace().take_while(|w| !w.starts_with('#'));
                if let Some(t) = w.next() { for e in w { m.insert(format!(".{e}"), t.to_string()); } }
            }
        }
        m
    })
}
fn find(t: &'static [(&str, &str)], k: &str) -> Option<&'static str> { t.iter().find(|x| x.0 == k).map(|x| x.1) }

/// `mimetypes.guess_type(name, strict=False)[0]`
pub fn guess(name: &str) -> Option<String> { let (t, c) = both(name); t.or_else(|| c.map(str::to_string)) }
/// `mimetypes.guess_type(name)[0]`
pub fn guess_strict(name: &str) -> Option<String> { both(name).0 }
fn both(name: &str) -> (Option<String>, Option<&'static str>) {
    let (b, e) = path::splitext(name);
    let (mut base, mut ext) = (b.to_string(), e.to_string());
    while let Some(s) = find(SUFFIX, &ext.to_lowercase()) {
        let j = base + s;
        let (b, e) = path::splitext(&j);
        (base, ext) = (b.to_string(), e.to_string());
    }
    if find(ENCODING, &ext).is_some() { ext = path::splitext(&base).1.to_string(); }
    let ext = ext.to_lowercase();
    (known().get(&ext).cloned(), find(COMMON, &ext))
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_give_pythons_types() {
        for (n, t) in [("a.HTML", Some("text/html")), ("a.tgz", Some("application/x-tar")), ("a.tar.gz", Some("application/x-tar")), ("a.gz", None), ("x", None), (".png", None), ("a.py", Some("text/x-python"))] {
            assert_eq!(super::guess(n).as_deref(), t, "{n}");
        }
    }
}
