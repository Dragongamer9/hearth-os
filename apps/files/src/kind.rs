//! File type detection: by extension first (fast), magic bytes as a fallback.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Folder,
    Image,
    Svg,
    Video,
    Audio,
    Pdf,
    Ebook,
    Comic,
    Document,
    Spreadsheet,
    Presentation,
    Text,
    Code,
    Font,
    Archive,
    DiskImage,
    Executable,
    Other,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Folder => "Folder",
            Kind::Image | Kind::Svg => "Image",
            Kind::Video => "Video",
            Kind::Audio => "Audio",
            Kind::Pdf => "PDF document",
            Kind::Ebook => "E-book",
            Kind::Comic => "Comic book",
            Kind::Document => "Document",
            Kind::Spreadsheet => "Spreadsheet",
            Kind::Presentation => "Presentation",
            Kind::Text => "Text",
            Kind::Code => "Source code",
            Kind::Font => "Font",
            Kind::Archive => "Archive",
            Kind::DiskImage => "Disk image",
            Kind::Executable => "Application",
            Kind::Other => "File",
        }
    }

    /// Whether a thumbnail can be generated for this kind.
    pub fn thumbnailable(self) -> bool {
        matches!(
            self,
            Kind::Image
                | Kind::Svg
                | Kind::Video
                | Kind::Audio
                | Kind::Pdf
                | Kind::Ebook
                | Kind::Comic
                | Kind::Document
                | Kind::Spreadsheet
                | Kind::Presentation
                | Kind::Text
                | Kind::Code
                | Kind::Font
        )
    }
}

pub fn ext(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn classify(path: &Path, is_dir: bool, executable: bool) -> Kind {
    if is_dir {
        return Kind::Folder;
    }
    let kind = match ext(path).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "ico" | "tga" | "qoi"
        | "hdr" | "pnm" | "pbm" | "pgm" | "ppm" | "dds" | "avif" | "heic" | "heif" | "jxl" | "exr" => Kind::Image,
        "svg" | "svgz" => Kind::Svg,
        "mp4" | "m4v" | "mkv" | "webm" | "mov" | "avi" | "wmv" | "flv" | "mpg" | "mpeg" | "m2ts" | "3gp"
        | "ogv" => Kind::Video,
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "wav" | "wma" | "aiff" | "aif" | "ape" | "wv" => {
            Kind::Audio
        }
        "pdf" => Kind::Pdf,
        "epub" => Kind::Ebook,
        "cbz" => Kind::Comic,
        "odt" | "doc" | "docx" | "rtf" => Kind::Document,
        "ods" | "xls" | "xlsx" | "csv" => Kind::Spreadsheet,
        "odp" | "ppt" | "pptx" => Kind::Presentation,
        "txt" | "md" | "log" | "ini" | "conf" | "cfg" | "nfo" => Kind::Text,
        "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "py" | "js" | "ts" | "tsx" | "jsx" | "go" | "java" | "kt" | "sh"
        | "bash" | "zsh" | "fish" | "toml" | "json" | "yaml" | "yml" | "xml" | "html" | "css" | "lua" | "rb"
        | "php" | "cs" | "swift" | "zig" | "gd" | "glsl" | "wgsl" | "sql" | "vala" => Kind::Code,
        "ttf" | "otf" | "ttc" | "woff" | "woff2" => Kind::Font,
        "zip" | "tar" | "gz" | "tgz" | "xz" | "txz" | "bz2" | "zst" | "7z" | "rar" | "lz" | "lzma" => Kind::Archive,
        "iso" | "img" | "qcow2" | "vdi" | "vmdk" => Kind::DiskImage,
        "appimage" | "exe" | "msi" | "desktop" | "flatpakref" => Kind::Executable,
        _ => Kind::Other,
    };
    if kind != Kind::Other {
        return kind;
    }
    if executable {
        return Kind::Executable;
    }
    sniff(path).unwrap_or(Kind::Other)
}

/// Magic-number detection for files without a helpful extension.
fn sniff(path: &Path) -> Option<Kind> {
    let t = infer::get_from_path(path).ok().flatten()?;
    Some(match t.matcher_type() {
        infer::MatcherType::Image => Kind::Image,
        infer::MatcherType::Video => Kind::Video,
        infer::MatcherType::Audio => Kind::Audio,
        infer::MatcherType::Archive => {
            if t.mime_type() == "application/pdf" {
                Kind::Pdf
            } else {
                Kind::Archive
            }
        }
        infer::MatcherType::Font => Kind::Font,
        infer::MatcherType::Doc => Kind::Document,
        infer::MatcherType::Book => Kind::Ebook,
        infer::MatcherType::Text => Kind::Text,
        infer::MatcherType::App => Kind::Executable,
        _ => return None,
    })
}

/// A MIME type for default-application lookup.
pub fn mime(path: &Path, kind: Kind) -> String {
    let e = ext(path);
    let m = match e.as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "heic" | "heif" => "image/heif",
        "jxl" => "image/jxl",
        "mp4" | "m4v" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "m4a" => "audio/mp4",
        "wav" => "audio/x-wav",
        "pdf" => "application/pdf",
        "epub" => "application/epub+zip",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" | "tgz" => "application/gzip",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "html" | "htm" => "text/html",
        "md" => "text/markdown",
        "json" => "application/json",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "iso" => "application/x-cd-image",
        "appimage" => "application/vnd.appimage",
        _ => match kind {
            Kind::Text | Kind::Code => "text/plain",
            Kind::Image => "image/*",
            Kind::Video => "video/*",
            Kind::Audio => "audio/*",
            _ => "application/octet-stream",
        },
    };
    m.to_string()
}
