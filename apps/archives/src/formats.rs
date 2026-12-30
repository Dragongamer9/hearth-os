//! Reading, extracting and creating archives, all in pure Rust.

use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    Tar,
    TarGz,
    TarXz,
    TarBz2,
    TarZst,
    SevenZ,
    Gz,
    Xz,
    Bz2,
    Zst,
}

impl Format {
    pub fn detect(path: &Path) -> Option<Format> {
        let name = path.file_name()?.to_string_lossy().to_lowercase();
        let ends = |s: &str| name.ends_with(s);
        Some(if ends(".tar.gz") || ends(".tgz") {
            Format::TarGz
        } else if ends(".tar.xz") || ends(".txz") {
            Format::TarXz
        } else if ends(".tar.bz2") || ends(".tbz2") || ends(".tbz") {
            Format::TarBz2
        } else if ends(".tar.zst") || ends(".tzst") {
            Format::TarZst
        } else if ends(".tar") {
            Format::Tar
        } else if ends(".zip") || ends(".cbz") || ends(".epub") || ends(".jar") || ends(".apk") {
            Format::Zip
        } else if ends(".7z") {
            Format::SevenZ
        } else if ends(".gz") {
            Format::Gz
        } else if ends(".xz") {
            Format::Xz
        } else if ends(".bz2") {
            Format::Bz2
        } else if ends(".zst") {
            Format::Zst
        } else {
            return None;
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Zip => "ZIP archive",
            Format::Tar => "Tar archive",
            Format::TarGz => "Tar archive (gzip)",
            Format::TarXz => "Tar archive (xz)",
            Format::TarBz2 => "Tar archive (bzip2)",
            Format::TarZst => "Tar archive (zstd)",
            Format::SevenZ => "7-Zip archive",
            Format::Gz => "gzip file",
            Format::Xz => "xz file",
            Format::Bz2 => "bzip2 file",
            Format::Zst => "zstd file",
        }
    }

    fn single_file(self) -> bool {
        matches!(self, Format::Gz | Format::Xz | Format::Bz2 | Format::Zst)
    }

    /// The archive's name without its archive extensions.
    pub fn stem(path: &Path) -> String {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        for ext in [
            ".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst", ".tgz", ".txz", ".tbz2", ".tbz", ".tzst", ".tar", ".zip", ".7z",
            ".gz", ".xz", ".bz2", ".zst", ".cbz", ".epub", ".jar", ".apk",
        ] {
            if name.to_lowercase().ends_with(ext) {
                return name[..name.len() - ext.len()].to_string();
            }
        }
        name
    }
}

#[derive(Debug, Clone)]
pub struct Item {
    /// Path inside the archive, `/`-separated, no leading slash.
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

/// Rejects absolute paths and `..` so archives can't write outside the destination.
pub fn safe_join(dest: &Path, inner: &str) -> Option<PathBuf> {
    let mut out = dest.to_path_buf();
    for comp in Path::new(inner).components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (out != dest).then_some(out)
}

fn open_tar(path: &Path, format: Format) -> io::Result<tar::Archive<Box<dyn Read>>> {
    let file = BufReader::new(File::open(path)?);
    let reader: Box<dyn Read> = match format {
        Format::Tar => Box::new(file),
        Format::TarGz => Box::new(flate2::read::MultiGzDecoder::new(file)),
        Format::TarBz2 => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        Format::TarXz => Box::new(xz_reader(file)?),
        Format::TarZst => Box::new(
            ruzstd::decoding::StreamingDecoder::new(file).map_err(|e| io::Error::other(e.to_string()))?,
        ),
        _ => unreachable!(),
    };
    Ok(tar::Archive::new(reader))
}

/// lzma-rs decodes whole streams; we hand tar a cursor over the result.
fn xz_reader<R: Read>(r: R) -> io::Result<io::Cursor<Vec<u8>>> {
    let mut input = BufReader::new(r);
    let mut out = Vec::new();
    lzma_rs::xz_decompress(&mut input, &mut out).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(io::Cursor::new(out))
}

fn single_reader(path: &Path, format: Format) -> io::Result<Box<dyn Read>> {
    let file = BufReader::new(File::open(path)?);
    Ok(match format {
        Format::Gz => Box::new(flate2::read::MultiGzDecoder::new(file)),
        Format::Bz2 => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        Format::Xz => Box::new(xz_reader(file)?),
        Format::Zst => Box::new(ruzstd::decoding::StreamingDecoder::new(file).map_err(|e| io::Error::other(e.to_string()))?),
        _ => unreachable!(),
    })
}

pub fn list(path: &Path) -> io::Result<(Format, Vec<Item>)> {
    let format = Format::detect(path).ok_or_else(|| io::Error::other("Not a supported archive"))?;
    let mut items = Vec::new();
    match format {
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(io::Error::other)?;
            for i in 0..zip.len() {
                let f = zip.by_index_raw(i).map_err(io::Error::other)?;
                items.push(Item {
                    path: f.name().trim_end_matches('/').to_string(),
                    size: f.size(),
                    is_dir: f.is_dir(),
                });
            }
        }
        Format::SevenZ => {
            let archive = sevenz_rust2::Archive::open(path).map_err(|e| io::Error::other(e.to_string()))?;
            for f in &archive.files {
                items.push(Item {
                    path: f.name.replace('\\', "/"),
                    size: f.size,
                    is_dir: f.is_directory,
                });
            }
        }
        f if f.single_file() => {
            items.push(Item {
                path: Format::stem(path),
                size: 0,
                is_dir: false,
            });
        }
        _ => {
            let mut tar = open_tar(path, format)?;
            for entry in tar.entries()? {
                let entry = entry?;
                let p = entry.path()?.to_string_lossy().trim_start_matches("./").trim_end_matches('/').to_string();
                if p.is_empty() {
                    continue;
                }
                items.push(Item {
                    is_dir: entry.header().entry_type().is_dir(),
                    size: entry.header().size().unwrap_or(0),
                    path: p,
                });
            }
        }
    }
    // Add implied parent folders so the tree is complete.
    let mut dirs: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for it in &items {
        let mut p = it.path.as_str();
        while let Some((parent, _)) = p.rsplit_once('/') {
            dirs.insert(parent.to_string());
            p = parent;
        }
    }
    for d in dirs {
        if !items.iter().any(|i| i.path == d) {
            items.push(Item {
                path: d,
                size: 0,
                is_dir: true,
            });
        }
    }
    Ok((format, items))
}

/// Shared progress for background jobs.
#[derive(Default, Clone)]
pub struct Progress {
    pub done: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    pub cancel: Arc<AtomicBool>,
}

impl Progress {
    fn add(&self, n: u64) -> io::Result<()> {
        self.done.fetch_add(n, Ordering::Relaxed);
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("Cancelled"));
        }
        Ok(())
    }

    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed);
        if t == 0 { 0.0 } else { (self.done.load(Ordering::Relaxed) as f32 / t as f32).min(1.0) }
    }
}

fn wanted(only: &Option<Vec<String>>, path: &str) -> bool {
    match only {
        None => true,
        Some(list) => list.iter().any(|w| path == w || path.starts_with(&format!("{w}/"))),
    }
}

fn copy_progress(mut r: impl Read, w: &mut impl Write, progress: &Progress) -> io::Result<()> {
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        w.write_all(&buf[..n])?;
        progress.add(n as u64)?;
    }
}

/// Extracts `archive` (or only the `only` subtrees) into `dest`.
pub fn extract(archive: &Path, dest: &Path, only: Option<Vec<String>>, progress: &Progress) -> io::Result<()> {
    let (format, items) = list(archive)?;
    let total: u64 = items.iter().filter(|i| wanted(&only, &i.path)).map(|i| i.size).sum();
    progress.total.store(total.max(1), Ordering::Relaxed);
    std::fs::create_dir_all(dest)?;
    let write_file = |inner: &str, reader: &mut dyn Read| -> io::Result<()> {
        let Some(out) = safe_join(dest, inner) else { return Ok(()) };
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut f = BufWriter::new(File::create(&out)?);
        copy_progress(reader, &mut f, progress)
    };
    match format {
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(File::open(archive)?).map_err(io::Error::other)?;
            for i in 0..zip.len() {
                let mut f = zip.by_index(i).map_err(io::Error::other)?;
                let name = f.name().trim_end_matches('/').to_string();
                if !wanted(&only, &name) {
                    continue;
                }
                if f.is_dir() {
                    if let Some(d) = safe_join(dest, &name) {
                        std::fs::create_dir_all(d)?;
                    }
                    continue;
                }
                let mode = f.unix_mode();
                write_file(&name, &mut f)?;
                if let (Some(mode), Some(out)) = (mode, safe_join(dest, &name)) {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(out, std::fs::Permissions::from_mode(mode & 0o777));
                }
            }
        }
        Format::SevenZ => {
            let mut reader = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty())
                .map_err(|e| io::Error::other(e.to_string()))?;
            let mut err: Option<io::Error> = None;
            reader
                .for_each_entries(|entry, r| {
                    let name = entry.name.replace('\\', "/");
                    if !wanted(&only, &name) {
                        // Still drain solid streams so later entries decode.
                        let _ = io::copy(r, &mut io::sink());
                        return Ok(true);
                    }
                    if entry.is_directory {
                        if let Some(d) = safe_join(dest, &name) {
                            let _ = std::fs::create_dir_all(d);
                        }
                        return Ok(true);
                    }
                    if let Err(e) = write_file(&name, r) {
                        err = Some(e);
                        return Ok(false);
                    }
                    Ok(true)
                })
                .map_err(|e| io::Error::other(e.to_string()))?;
            if let Some(e) = err {
                return Err(e);
            }
        }
        f if f.single_file() => {
            let mut r = single_reader(archive, format)?;
            write_file(&Format::stem(archive), &mut r)?;
        }
        _ => {
            let mut tar = open_tar(archive, format)?;
            for entry in tar.entries()? {
                let mut entry = entry?;
                let name = entry.path()?.to_string_lossy().trim_start_matches("./").trim_end_matches('/').to_string();
                if name.is_empty() || !wanted(&only, &name) {
                    continue;
                }
                let Some(out) = safe_join(dest, &name) else { continue };
                let kind = entry.header().entry_type();
                if kind.is_dir() {
                    std::fs::create_dir_all(&out)?;
                } else if kind.is_symlink() {
                    if let (Ok(Some(target)), Some(parent)) = (entry.link_name(), out.parent()) {
                        std::fs::create_dir_all(parent)?;
                        let _ = std::os::unix::fs::symlink(target, &out);
                    }
                } else if kind.is_file() {
                    let mode = entry.header().mode().ok();
                    write_file(&name, &mut entry)?;
                    if let Some(mode) = mode {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o777));
                    }
                }
            }
        }
    }
    Ok(())
}

/// A sensible place to extract to: next to the archive, in a folder named after
/// it, unless everything already sits in a single top-level folder.
pub fn default_destination(archive: &Path, items: &[Item]) -> PathBuf {
    let parent = archive.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    let tops: std::collections::BTreeSet<&str> = items.iter().map(|i| i.path.split('/').next().unwrap_or("")).collect();
    if tops.len() == 1 && items.len() > 1 && !parent.join(tops.iter().next().unwrap()).exists() {
        return parent;
    }
    let stem = Format::stem(archive);
    let mut dest = parent.join(&stem);
    let mut n = 2;
    while dest.exists() {
        dest = parent.join(format!("{stem} ({n})"));
        n += 1;
    }
    dest
}

fn walk(base: &Path, path: &Path, out: &mut Vec<(PathBuf, String)>) -> io::Result<()> {
    let rel = path.strip_prefix(base).unwrap_or(path).to_string_lossy().into_owned();
    out.push((path.to_path_buf(), rel));
    if path.is_dir() && !path.is_symlink() {
        let mut children: Vec<PathBuf> = std::fs::read_dir(path)?.flatten().map(|e| e.path()).collect();
        children.sort();
        for c in children {
            walk(base, &c, out)?;
        }
    }
    Ok(())
}

/// Creates `output` (format from its extension) containing `inputs`.
pub fn create(output: &Path, inputs: &[PathBuf], progress: &Progress) -> io::Result<()> {
    let format = Format::detect(output).ok_or_else(|| io::Error::other("Unknown archive type"))?;
    let mut entries = Vec::new();
    for input in inputs {
        let base = input.parent().unwrap_or(Path::new("/"));
        walk(base, input, &mut entries)?;
    }
    let total: u64 = entries.iter().filter_map(|(p, _)| std::fs::metadata(p).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
    progress.total.store(total.max(1), Ordering::Relaxed);
    match format {
        Format::Zip => {
            let mut zip = zip::ZipWriter::new(File::create(output)?);
            for (path, rel) in &entries {
                use std::os::unix::fs::PermissionsExt;
                let meta = std::fs::metadata(path)?;
                let opts = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(meta.permissions().mode() & 0o777)
                    .large_file(meta.len() > u32::MAX as u64);
                if meta.is_dir() {
                    zip.add_directory(rel.as_str(), opts).map_err(io::Error::other)?;
                } else {
                    zip.start_file(rel.as_str(), opts).map_err(io::Error::other)?;
                    copy_progress(File::open(path)?, &mut zip, progress)?;
                }
            }
            zip.finish().map_err(io::Error::other)?;
        }
        Format::SevenZ => {
            let mut writer = sevenz_rust2::ArchiveWriter::create(output).map_err(|e| io::Error::other(e.to_string()))?;
            for (path, rel) in &entries {
                let entry = sevenz_rust2::ArchiveEntry::from_path(path, rel.clone());
                if path.is_dir() {
                    writer
                        .push_archive_entry::<File>(entry, None)
                        .map_err(|e| io::Error::other(e.to_string()))?;
                } else {
                    writer
                        .push_archive_entry(entry, Some(File::open(path)?))
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    progress.add(std::fs::metadata(path).map(|m| m.len()).unwrap_or(0))?;
                }
            }
            writer.finish()?;
        }
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz | Format::TarZst => {
            let file = BufWriter::new(File::create(output)?);
            let writer: Box<dyn Write> = match format {
                Format::Tar => Box::new(file),
                Format::TarGz => Box::new(flate2::write::GzEncoder::new(file, flate2::Compression::default())),
                Format::TarBz2 => Box::new(bzip2::write::BzEncoder::new(file, bzip2::Compression::default())),
                _ => {
                    // xz/zstd compress in memory, then write.
                    let mut tar = tar::Builder::new(Vec::new());
                    for (path, rel) in &entries {
                        tar.append_path_with_name(path, rel)?;
                        progress.add(std::fs::metadata(path).map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0))?;
                    }
                    let data = tar.into_inner()?;
                    let mut out = file;
                    if format == Format::TarXz {
                        lzma_rs::xz_compress(&mut io::Cursor::new(data), &mut out)?;
                    } else {
                        ruzstd::encoding::compress(io::Cursor::new(data), &mut out, ruzstd::encoding::CompressionLevel::Fastest);
                    }
                    out.flush()?;
                    return Ok(());
                }
            };
            let mut tar = tar::Builder::new(writer);
            for (path, rel) in &entries {
                tar.append_path_with_name(path, rel)?;
                progress.add(std::fs::metadata(path).map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0))?;
            }
            tar.into_inner()?.flush()?;
        }
        _ => return Err(io::Error::other("Can't create single-file compressed archives here")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_escaping_paths() {
        let d = Path::new("/tmp/x");
        assert!(safe_join(d, "../etc/passwd").is_none());
        assert!(safe_join(d, "/etc/passwd").is_none());
        assert_eq!(safe_join(d, "a/b.txt"), Some(PathBuf::from("/tmp/x/a/b.txt")));
    }

    #[test]
    fn stems() {
        assert_eq!(Format::stem(Path::new("/a/linux-6.1.tar.xz")), "linux-6.1");
        assert_eq!(Format::stem(Path::new("photos.zip")), "photos");
    }

    #[test]
    fn roundtrip_formats() {
        let dir = std::env::temp_dir().join(format!("lumen-archives-test-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();
        std::fs::write(src.join("sub/b.txt"), vec![7u8; 10_000]).unwrap();
        for ext in ["zip", "tar", "tar.gz", "tar.bz2", "tar.xz", "tar.zst", "7z"] {
            let out = dir.join(format!("test.{ext}"));
            create(&out, &[src.clone()], &Progress::default()).unwrap();
            let (_, items) = list(&out).unwrap();
            assert!(items.iter().any(|i| i.path.ends_with("sub/b.txt")), "{ext}: {items:?}");
            let dest = dir.join(format!("out-{ext}"));
            extract(&out, &dest, None, &Progress::default()).unwrap();
            assert_eq!(std::fs::read(dest.join("src/a.txt")).unwrap(), b"hello", "{ext}");
            assert_eq!(std::fs::read(dest.join("src/sub/b.txt")).unwrap().len(), 10_000, "{ext}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
