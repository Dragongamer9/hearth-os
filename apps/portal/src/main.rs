use std::{collections::{HashMap, HashSet}, ffi::{OsStr, OsString}, os::unix::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, process::Stdio};

use futures_lite::{future, io::AsyncReadExt};
use zbus::{Connection, interface, zvariant::{ObjectPath, OwnedValue, Value}};

#[path = "../../picker/src/protocol.rs"]
mod protocol;
use protocol::{Filter, Request, Response};

const PATH: &str = "/org/freedesktop/portal/desktop";
type Results = HashMap<String, OwnedValue>;
type Reply = (u32, Results);
const GTK: &str = "org.freedesktop.impl.portal.desktop.gtk";
const CHOOSER: &str = "org.freedesktop.impl.portal.FileChooser";

async fn delegate(
    connection: &Connection, method: &str, handle: ObjectPath<'_>,
    app_id: String, parent_window: String, title: String, options: Results,
) -> zbus::fdo::Result<Reply> {
    let (send, recv) = async_channel::bounded(1);
    connection.object_server().at(handle.clone(), Pending(send)).await?;
    // GTK owns a Request on its own bus name. Keep a Lumen Request at the same
    // path so the frontend can cancel through the backend it originally chose.
    let body = (handle.clone(), app_id, parent_window, title, options);
    let call = connection.call_method(Some(GTK), PATH, Some(CHOOSER), method, &body);
    let result = future::race(
        async { Some(call.await) },
        async { let _ = recv.recv().await; None },
    ).await;
    let reply = match result {
        Some(Ok(message)) => message.body().deserialize::<Reply>().map_err(Into::into),
        Some(Err(error)) => Err(zbus::fdo::Error::Failed(format!("GTK file chooser fallback failed: {error}"))),
        None => {
            let _ = connection.call_method(Some(GTK), handle.as_str(),
                Some("org.freedesktop.impl.portal.Request"), "Close", &()).await;
            Ok((1, Results::new()))
        }
    };
    let _ = connection.object_server().remove::<Pending, _>(handle).await;
    reply
}

fn uri(path: &[u8]) -> String {
    let mut out = String::from("file://");
    for byte in path {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'-' | b'~' => out.push(*byte as char),
            byte => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

struct Pending(async_channel::Sender<()>);

#[interface(name = "org.freedesktop.impl.portal.Request")]
impl Pending {
    fn close(&self) {
        let _ = self.0.try_send(());
    }
}

struct Backend;

fn watch_display() -> std::io::Result<async_channel::Receiver<()>> {
    use std::{io::Read, os::unix::net::UnixStream};

    let display = std::env::var_os("WAYLAND_DISPLAY")
        .ok_or_else(|| std::io::Error::other("WAYLAND_DISPLAY is not set"))?;
    let mut path = PathBuf::from(display);
    if !path.is_absolute() {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .ok_or_else(|| std::io::Error::other("XDG_RUNTIME_DIR is not set"))?;
        path = PathBuf::from(runtime).join(path);
    }
    // D-Bus activation is parented by the bus, not by the compositor. Hold a
    // connection to this exact display so a reused socket name on next login
    // cannot keep an obsolete backend alive. No requests or globals are needed.
    let mut display = UnixStream::connect(path)?;
    let (send, recv) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let mut byte = [0];
        loop {
            match display.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => continue,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let _ = send.send_blocking(());
    });
    Ok(recv)
}

fn flag(options: &Results, key: &str) -> bool {
    options.get(key).and_then(|v| bool::try_from(v).ok()).unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { Open, Save, SaveFiles }

/// A byte-string option. The portal's paths are NUL-terminated.
fn path_option(options: &Results, key: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = options.get(key).and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok()).unwrap_or_default();
    if bytes.last() == Some(&0) { bytes.pop(); }
    bytes
}

fn request(title: String, options: &Results, mode: Mode) -> Request {
    let mut filters: Vec<Filter> = options.get("filters").and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok()).unwrap_or_default();
    let current: Option<Filter> = options.get("current_filter").and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok());
    let filter = current.map(|current| {
        filters.iter().position(|f| *f == current).unwrap_or_else(|| {
            filters.push(current);
            filters.len() - 1
        })
    }).unwrap_or(0);
    let mut folder = path_option(options, "current_folder");
    let mut name = options.get("current_name").and_then(|v| <&str>::try_from(v).ok()).unwrap_or("").as_bytes().to_vec();
    // current_file names an existing document to save over; it wins, as in GTK.
    let file = path_option(options, "current_file");
    if let Some(slash) = file.iter().rposition(|b| *b == b'/') {
        folder = file[..slash.max(1)].to_vec();
        name = file[slash + 1..].to_vec();
    }
    let default_label = match mode { Mode::Open => "Open", Mode::Save => "Save", Mode::SaveFiles => "Save here" };
    Request {
        title,
        accept_label: options.get("accept_label").and_then(|v| <&str>::try_from(v).ok()).unwrap_or(default_label).replace('_', ""),
        multiple: mode == Mode::Open && flag(options, "multiple"),
        directory: mode == Mode::SaveFiles || (mode == Mode::Open && flag(options, "directory")),
        save: mode != Mode::Open,
        folder, filters, filter, name,
    }
}

/// Whether the picker's answer is the kind of path the request asked for.
fn acceptable(request: &Request, path: &Path) -> bool {
    path.is_absolute() && if request.directory { path.is_dir() }
        else if request.save { !path.is_dir() && path.parent().is_some_and(Path::is_dir) }
        else { path.is_file() }
}

/// A destination for `name` in `dir` that neither exists nor repeats an earlier
/// one. Batch saves have no prompt per file, so they must not overwrite.
fn unique_in(dir: &Path, name: &[u8], taken: &mut HashSet<PathBuf>) -> Option<PathBuf> {
    let base = Path::new(OsStr::from_bytes(name)).file_name()?.as_bytes();
    let dot = base.iter().rposition(|b| *b == b'.').filter(|i| *i > 0).unwrap_or(base.len());
    (0u32..).map(|n| {
        if n == 0 { return dir.join(OsStr::from_bytes(base)); }
        let mut numbered = base[..dot].to_vec();
        numbered.extend_from_slice(format!(" ({n})").as_bytes());
        numbered.extend_from_slice(&base[dot..]);
        dir.join(OsString::from_vec(numbered))
    }).find(|path| !taken.contains(path) && std::fs::symlink_metadata(path).is_err())
        .inspect(|path| { taken.insert(path.clone()); })
}

async fn choose(request: &Request, files: &[Vec<u8>], cancel: async_channel::Receiver<()>) -> zbus::fdo::Result<Reply> {
    // Installed together; activation does not depend on the D-Bus daemon's PATH.
    let picker = std::env::current_exe().map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?
        .with_file_name("lumen-picker");
    let mut child = async_process::Command::new(picker)
        .arg("--request").arg(serde_json::to_string(request).unwrap())
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::inherit())
        .kill_on_drop(true).reap_on_drop(true).spawn()
        .map_err(|e| zbus::fdo::Error::Failed(format!("could not start Lumen picker: {e}")))?;
    let mut stdout = child.stdout.take().unwrap();
    let mut bytes = Vec::new();
    let read = future::race(
        async { Some(stdout.read_to_end(&mut bytes).await) },
        async { let _ = cancel.recv().await; None },
    ).await;
    if read.is_none() {
        let _ = child.kill();
        let _ = child.status().await;
        return Ok((1, Results::new()));
    }
    let status = child.status().await.map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
    if !status.success() || read.unwrap().is_err() {
        return Ok((2, Results::new()));
    }
    // Closing the window or Escape produces no output and is cancellation.
    if bytes.is_empty() { return Ok((1, Results::new())); }
    let response: Response = serde_json::from_slice(&bytes)
        .map_err(|e| zbus::fdo::Error::Failed(format!("invalid picker response: {e}")))?;
    if response.paths.is_empty() { return Ok((1, Results::new())); }
    if !request.multiple && response.paths.len() != 1 {
        return Ok((2, Results::new()));
    }
    let paths: Vec<PathBuf> = response.paths.into_iter().map(|bytes| PathBuf::from(OsString::from_vec(bytes))).collect();
    if !paths.iter().all(|path| acceptable(request, path)) {
        return Ok((2, Results::new()));
    }
    let mut uris = Vec::new();
    if request.save && request.directory {
        // SaveFiles answers with one destination per file, not the folder.
        let mut taken = HashSet::new();
        for name in files {
            let Some(path) = unique_in(&paths[0], name, &mut taken) else { return Ok((2, Results::new())) };
            uris.push(uri(path.as_os_str().as_bytes()));
        }
    } else {
        uris.extend(paths.iter().map(|path| uri(path.as_os_str().as_bytes())));
    }
    let mut result = Results::new();
    result.insert("uris".into(), OwnedValue::try_from(Value::from(uris)).unwrap());
    if let Some(filter) = request.filters.get(response.filter) {
        result.insert("current_filter".into(), OwnedValue::try_from(Value::from(filter.clone())).unwrap());
    }
    Ok((0, result))
}

/// Application-specific choices are only drawn by the GTK chooser.
fn has_choices(options: &Results) -> zbus::fdo::Result<bool> {
    let Some(choices) = options.get("choices") else { return Ok(false) };
    let choices: Vec<(String, String, Vec<(String, String)>, String)> = choices.try_clone()
        .and_then(TryInto::try_into).map_err(|e| zbus::fdo::Error::InvalidArgs(e.to_string()))?;
    Ok(!choices.is_empty())
}

async fn native(connection: &Connection, handle: ObjectPath<'_>, request: Request, files: Vec<Vec<u8>>) -> zbus::fdo::Result<Reply> {
    let (send, recv) = async_channel::bounded(1);
    connection.object_server().at(handle.clone(), Pending(send)).await?;
    let result = choose(&request, &files, recv).await;
    let _ = connection.object_server().remove::<Pending, _>(handle).await;
    result
}

#[interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl Backend {
    async fn open_file(
        &self, handle: ObjectPath<'_>, app_id: String, parent_window: String,
        title: String, options: Results, #[zbus(connection)] connection: &Connection,
    ) -> zbus::fdo::Result<Reply> {
        if has_choices(&options)? {
            return delegate(connection, "OpenFile", handle, app_id, parent_window, title, options).await;
        }
        native(connection, handle, request(title, &options, Mode::Open), Vec::new()).await
    }

    async fn save_file(&self, handle: ObjectPath<'_>, app_id: String, parent_window: String, title: String, options: Results, #[zbus(connection)] connection: &Connection) -> zbus::fdo::Result<Reply> {
        if has_choices(&options)? {
            return delegate(connection, "SaveFile", handle, app_id, parent_window, title, options).await;
        }
        native(connection, handle, request(title, &options, Mode::Save), Vec::new()).await
    }

    async fn save_files(&self, handle: ObjectPath<'_>, app_id: String, parent_window: String, title: String, options: Results, #[zbus(connection)] connection: &Connection) -> zbus::fdo::Result<Reply> {
        if has_choices(&options)? {
            return delegate(connection, "SaveFiles", handle, app_id, parent_window, title, options).await;
        }
        let files: Vec<Vec<u8>> = options.get("files").and_then(|v| v.try_clone().ok())
            .and_then(|v| v.try_into().ok()).unwrap_or_default();
        let files = files.into_iter().map(|mut name| { if name.last() == Some(&0) { name.pop(); } name }).collect();
        native(connection, handle, request(title, &options, Mode::SaveFiles), files).await
    }
}

fn main() -> zbus::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--start-frontend") {
        use std::os::unix::process::CommandExt;
        let connection = zbus::blocking::Connection::session()?;
        let activated = connection.call_method(Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "StartServiceByName",
            &("org.freedesktop.portal.Desktop", 0u32));
        if activated.is_ok() { return Ok(()); }
        eprintln!("Lumen: portal activation failed; starting session frontend directly: {}", activated.unwrap_err());
        drop(connection);
        let frontend = ["/usr/libexec/xdg-desktop-portal", "/usr/lib/xdg-desktop-portal"]
            .into_iter().find(|path| std::path::Path::new(path).is_file());
        if let Some(frontend) = frontend {
            // exec preserves the parent-death signal set by the session's
            // setpriv launcher. No --replace: an existing frontend wins.
            let error = std::process::Command::new(frontend).exec();
            eprintln!("Lumen: could not execute portal frontend: {error}");
        } else {
            eprintln!("Lumen: xdg-desktop-portal frontend is not installed");
        }
        std::process::exit(1);
    }
    let display_closed = watch_display().map_err(zbus::Error::from)?;
    future::block_on(async {
        let connection = zbus::connection::Builder::session()?
            .name("org.freedesktop.impl.portal.desktop.lumen")?
            .serve_at(PATH, Backend)?.build().await?;
        future::race(
            async { connection.closed().await; },
            async {
                let _ = display_closed.recv().await;
                eprintln!("Lumen portal: display disconnected; releasing backend bus name");
            },
        ).await;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uri_encodes_raw_filename_bytes() {
        assert_eq!(uri(b"/tmp/a #?%\n\xff.png"), "file:///tmp/a%20%23%3F%25%0A%FF.png");
    }

    #[test]
    fn batch_saves_never_reuse_or_overwrite_a_name() {
        let dir = std::env::temp_dir().join(format!("lumen-portal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "existing").unwrap();
        let mut taken = HashSet::new();
        let mut name = |name: &[u8]| unique_in(&dir, name, &mut taken).map(|p| p.file_name().unwrap().to_owned());
        assert_eq!(name(b"a.txt").unwrap(), "a (1).txt");
        assert_eq!(name(b"a.txt").unwrap(), "a (2).txt");
        assert_eq!(name(b"../up/.hidden").unwrap(), ".hidden");
        assert_eq!(name(b".hidden").unwrap(), ".hidden (1)");
        assert_eq!(name(b".."), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_requests_use_the_suggested_name_or_existing_file() {
        let mut options = Results::new();
        options.insert("current_name".into(), OwnedValue::try_from(Value::from("report.pdf")).unwrap());
        let saved = request("Save".into(), &options, Mode::Save);
        assert!(saved.save && !saved.directory && !saved.multiple);
        assert_eq!((saved.name.as_slice(), saved.accept_label.as_str()), (&b"report.pdf"[..], "Save"));
        options.insert("current_file".into(), OwnedValue::try_from(Value::from(b"/srv/docs/old.txt\0".to_vec())).unwrap());
        let saved = request("Save".into(), &options, Mode::Save);
        assert_eq!((saved.folder.as_slice(), saved.name.as_slice()), (&b"/srv/docs"[..], &b"old.txt"[..]));
    }
}
