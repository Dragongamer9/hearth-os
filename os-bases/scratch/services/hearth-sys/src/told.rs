//! What somebody asked of hearth-sys, in the log: what, which program asked, how it ended and how long it took (a password somebody typed counts).

use std::future::Future;
use std::time::Instant;

use hearth_log::{Event, Level};
use zbus::message::Header;
use zbus::{fdo, Connection};

fn how_serious(e: &fdo::Error) -> Level {
    match e {
        // refused, or asked for wrongly: nothing here is broken
        fdo::Error::AccessDenied(_) | fdo::Error::InvalidArgs(_) | fdo::Error::NotSupported(_) => Level::Warn,
        _ => Level::Error,
    }
}

pub async fn told<T>(conn: &Connection, hdr: &Header<'_>, what: String, work: impl Future<Output = fdo::Result<T>>) -> fdo::Result<T> {
    let begun = Instant::now();
    let r = work.await;
    let took = begun.elapsed().as_millis() as u64;
    // (asked for after it's done: nobody waits for the log)
    let by = match crate::auth::sender_pid(conn, hdr).await {
        Ok(p) => std::fs::read_to_string(format!("/proc/{p}/comm")).map(|c| c.trim().to_string()).unwrap_or_else(|_| "a program that has ended".into()),
        Err(_) => "a program that has ended".into(),
    };
    let (level, how) = match &r {
        Ok(_) => (Level::Info, "done".to_string()),
        Err(e) => (how_serious(e), format!("not done: {e}")),
    };
    hearth_log::event(Event::new("hearth-sys", level, &format!("{what} (asked by {by})")).ended(&how).took(took));
    r
}
