//! Lumen's polkit authentication agent: when an app asks for administrator
//! rights, polkit calls us and the shell shows a password dialog.
//!
//! zbus serves the agent object on the system bus; `BeginAuthentication`
//! forwards the request to the compositor loop and waits for the dialog's
//! answer. Passwords are checked by polkit's own helper.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    process::{Command, Stdio},
};

use smithay::reexports::calloop::channel::Sender;
use tracing::{info, warn};
use zbus::{
    interface,
    zvariant::{OwnedValue, Value},
};

const PATH: &str = "/org/lumen/PolicyKit1/AuthenticationAgent";
const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
const HELPER: [&str; 2] = ["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1"];

/// A request for the shell to show.
pub struct AuthRequest {
    pub cookie: String,
    pub message: String,
    pub action_id: String,
    pub user: String,
    /// The dialog's outcome: Ok once polkit accepted a password, Err if dismissed.
    pub reply: async_channel::Sender<Result<(), ()>>,
}

pub enum AgentEvent {
    Begin(AuthRequest),
    Cancel(String),
}

struct Agent {
    tx: Sender<AgentEvent>,
}

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> zbus::fdo::Result<()> {
        let user = pick_user(&identities).ok_or_else(|| zbus::fdo::Error::Failed("No user to authenticate as".into()))?;
        let (reply, answer) = async_channel::bounded(1);
        self.tx
            .send(AgentEvent::Begin(AuthRequest { cookie, message, action_id, user, reply }))
            .map_err(|_| zbus::fdo::Error::Failed("Shell is gone".into()))?;
        match answer.recv().await {
            Ok(Ok(())) => Ok(()),
            _ => Err(zbus::fdo::Error::Failed("Authentication dismissed".into())),
        }
    }

    fn cancel_authentication(&self, cookie: String) {
        let _ = self.tx.send(AgentEvent::Cancel(cookie));
    }
}

/// Prefer authenticating as ourselves; otherwise the first listed user (an admin).
fn pick_user(identities: &[(String, HashMap<String, OwnedValue>)]) -> Option<String> {
    let uids: Vec<u32> = identities
        .iter()
        .filter(|(kind, _)| kind == "unix-user")
        .filter_map(|(_, d)| d.get("uid").and_then(|v| u32::try_from(v).ok()))
        .collect();
    let me = current_uid();
    let uid = uids.iter().copied().find(|u| *u == me).or_else(|| uids.first().copied())?;
    user_name(uid)
}

fn current_uid() -> u32 {
    // /proc/self is always there; avoids pulling in libc just for getuid().
    std::fs::metadata("/proc/self").map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap_or(u32::MAX)
}

fn user_name(uid: u32) -> Option<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 2 && f[2].parse() == Ok(uid)).then(|| f[0].to_string())
    })
}

/// Our logind session: from the environment, from logind by PID, or our
/// user's session on seat0 (for processes started outside it).
pub(crate) fn session_id(conn: &zbus::blocking::Connection) -> Option<String> {
    if let Some(id) = std::env::var("XDG_SESSION_ID").ok().filter(|s| !s.is_empty()) {
        return Some(id);
    }
    let by_pid = conn
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "GetSessionByPID",
            &(std::process::id()),
        )
        .ok()
        .and_then(|m| m.body().deserialize::<zbus::zvariant::OwnedObjectPath>().ok());
    if let Some(path) = by_pid {
        let id = conn
            .call_method(
                Some("org.freedesktop.login1"),
                path.as_str(),
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &("org.freedesktop.login1.Session", "Id"),
            )
            .ok()
            .and_then(|m| m.body().deserialize::<OwnedValue>().ok())
            .and_then(|v| String::try_from(v).ok());
        if id.is_some() {
            return id;
        }
    }
    let me = current_uid();
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "ListSessions",
        &(),
    )
    .ok()
    .and_then(|m| m.body().deserialize::<Vec<(String, u32, String, String, zbus::zvariant::OwnedObjectPath)>>().ok())?
    .into_iter()
    .find(|(_, uid, _, seat, _)| *uid == me && seat == "seat0")
    .map(|(id, ..)| id)
}

/// Keeps the agent registered for as long as it lives.
pub struct PolkitAgent {
    _conn: zbus::blocking::Connection,
}

impl PolkitAgent {
    pub fn start(tx: Sender<AgentEvent>) -> Option<PolkitAgent> {
        let conn = zbus::blocking::connection::Builder::system()
            .and_then(|b| b.serve_at(PATH, Agent { tx }))
            .and_then(|b| b.build());
        let conn = match conn {
            Ok(c) => c,
            Err(err) => {
                warn!("polkit agent disabled, no system bus: {err}");
                return None;
            }
        };
        let Some(session) = session_id(&conn) else {
            warn!("polkit agent disabled: not in a login session");
            return None;
        };
        let subject: (&str, HashMap<&str, Value>) = ("unix-session", HashMap::from([("session-id", Value::from(session.as_str()))]));
        let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
        let result = conn.call_method(
            Some("org.freedesktop.PolicyKit1"),
            "/org/freedesktop/PolicyKit1/Authority",
            Some("org.freedesktop.PolicyKit1.Authority"),
            "RegisterAuthenticationAgent",
            &(subject, locale.as_str(), PATH),
        );
        match result {
            Ok(_) => {
                info!(session, "polkit authentication agent registered");
                Some(PolkitAgent { _conn: conn })
            }
            Err(err) => {
                warn!("couldn't register the polkit agent (another one running?): {err}");
                None
            }
        }
    }
}

/// Checks `password` for `user` against polkit's `cookie`. Blocking: call from
/// a worker thread.
///
/// polkit now runs its helper as a socket-activated service, and the helper
/// isn't setuid: started directly, it can't read the password database and every
/// password looks wrong. Older systems have no socket and a setuid helper.
pub fn authenticate(user: &str, cookie: &str, password: &str) -> Result<(), String> {
    if let Ok(socket) = UnixStream::connect(HELPER_SOCKET) {
        let writer = socket.try_clone().map_err(|e| format!("Couldn't talk to polkit's helper: {e}"))?;
        // The service has no arguments, so it reads the user before the cookie.
        return converse(BufReader::new(socket), writer, &format!("{user}\n{cookie}\n"), password);
    }
    let helper = HELPER.iter().find(|p| std::path::Path::new(p).exists()).ok_or("polkit's helper is missing")?;
    let mut child = Command::new(helper)
        .arg(user)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't start polkit's helper: {e}"))?;
    let stdin = child.stdin.take().ok_or("no helper stdin")?;
    let stdout = child.stdout.take().ok_or("no helper stdout")?;
    let result = converse(BufReader::new(stdout), stdin, &format!("{cookie}\n"), password);
    let _ = child.wait();
    result
}

/// Sends `opening`, then answers the helper's PAM prompts until it gives a result.
fn converse(reader: impl BufRead, mut writer: impl Write, opening: &str, password: &str) -> Result<(), String> {
    let _ = writer.write_all(opening.as_bytes());
    let mut message = None;
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if line.starts_with("PAM_PROMPT_ECHO_OFF") || line.starts_with("PAM_PROMPT_ECHO_ON") {
            let _ = writeln!(writer, "{password}");
        } else if let Some(text) = line.strip_prefix("PAM_ERROR_MSG ") {
            message = Some(text.to_string());
        } else if line == "SUCCESS" {
            return Ok(());
        } else if line == "FAILURE" {
            break;
        }
    }
    Err(message.unwrap_or_else(|| "Incorrect password".into()))
}

impl crate::state::Lumen {
    /// Registers the agent and routes its requests into the shell.
    pub fn start_polkit_agent(&mut self) {
        use smithay::reexports::calloop::channel::{self, Event};
        let (tx, rx) = channel::channel::<AgentEvent>();
        let _ = self.loop_handle.insert_source(rx, |event, _, state| {
            if let Event::Msg(event) = event {
                match event {
                    AgentEvent::Begin(request) => {
                        state.auth_queue.push_back(request);
                        state.auth_next();
                    }
                    AgentEvent::Cancel(cookie) => {
                        if state.auth.as_ref().is_some_and(|d| d.request.cookie == cookie) {
                            if let Some(d) = state.auth.take() {
                                d.finish(false);
                            }
                            state.auth_next();
                        }
                        state.auth_queue.retain(|r| r.cookie != cookie);
                    }
                }
                state.queue_redraw_all();
            }
        });
        let (results, rx) = channel::channel::<(String, Result<(), String>)>();
        let _ = self.loop_handle.insert_source(rx, |event, _, state| {
            if let Event::Msg((cookie, result)) = event
                && state.auth.as_ref().is_some_and(|d| d.request.cookie == cookie)
            {
                match result {
                    Ok(()) => {
                        if let Some(d) = state.auth.take() {
                            d.finish(true);
                        }
                        state.auth_next();
                    }
                    Err(e) => {
                        if let Some(d) = state.auth.as_mut() {
                            d.failed(e);
                        }
                    }
                }
                state.queue_redraw_all();
            }
        });
        self.auth_results = Some(results);
        self.polkit_agent = PolkitAgent::start(tx);
    }

    /// Shows the next waiting request, if the dialog is free.
    pub fn auth_next(&mut self) {
        if self.auth.is_none()
            && let Some(request) = self.auth_queue.pop_front()
        {
            info!(action = request.action_id, "asking for authentication");
            self.auth = Some(crate::ui::polkit::AuthDialog::new(request));
        }
    }

    pub fn auth_submit(&mut self) {
        let Some(d) = self.auth.as_mut() else { return };
        if d.busy {
            return;
        }
        d.busy = true;
        d.error = None;
        let (user, cookie, password) = (d.request.user.clone(), d.request.cookie.clone(), std::mem::take(&mut d.password));
        let results = self.auth_results.clone();
        std::thread::spawn(move || {
            let result = authenticate(&user, &cookie, &password);
            if let Some(tx) = results {
                let _ = tx.send((cookie, result));
            }
        });
    }

    pub fn auth_cancel(&mut self) {
        if let Some(d) = self.auth.take() {
            d.finish(false);
        }
        self.auth_next();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    /// Plays the socket-activated helper; returns what the agent sent it.
    fn run_helper(replies: &'static str) -> (Result<(), String>, String) {
        let (agent, helper) = UnixStream::pair().unwrap();
        let writer = agent.try_clone().unwrap();
        let server = std::thread::spawn(move || {
            let mut input = BufReader::new(helper.try_clone().unwrap());
            let mut seen = String::new();
            // The user and the cookie, then one answer to the prompt.
            for _ in 0..2 {
                input.read_line(&mut seen).unwrap();
            }
            (&helper).write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
            input.read_line(&mut seen).unwrap();
            (&helper).write_all(replies.as_bytes()).unwrap();
            seen
        });
        let result = converse(BufReader::new(agent), writer, "pc\ncookie\n", "secret");
        (result, server.join().unwrap())
    }

    #[test]
    fn socket_helper_gets_user_cookie_then_password() {
        let (result, seen) = run_helper("SUCCESS\n");
        assert_eq!(result, Ok(()));
        assert_eq!(seen, "pc\ncookie\nsecret\n");
    }

    #[test]
    fn helper_failure_reports_its_message() {
        let (result, _) = run_helper("PAM_ERROR_MSG Account locked\nFAILURE\n");
        assert_eq!(result, Err("Account locked".to_string()));
        let (result, _) = run_helper("FAILURE\n");
        assert_eq!(result, Err("Incorrect password".to_string()));
    }

    #[test]
    fn helper_closing_early_is_a_failure() {
        let (agent, helper) = UnixStream::pair().unwrap();
        drop(helper);
        let writer = agent.try_clone().unwrap();
        let mut unused = String::new();
        let _ = (&agent).read_to_string(&mut unused);
        assert!(converse(BufReader::new(agent), writer, "pc\ncookie\n", "secret").is_err());
    }
}
