//! org.freedesktop.locale1: the system's language and formats (locale.conf) and the keyboard (vconsole.conf), read by the
//! session at sign-in, in /etc.

use crate::{auth, store};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{fdo, interface, Connection};

const KEYS: [&str; 14] = [
    "LANG", "LANGUAGE", "LC_CTYPE", "LC_NUMERIC", "LC_TIME", "LC_COLLATE", "LC_MONETARY", "LC_MESSAGES", "LC_PAPER", "LC_NAME", "LC_ADDRESS", "LC_TELEPHONE", "LC_MEASUREMENT", "LC_IDENTIFICATION",
];

fn conf(name: &str) -> Vec<(String, String)> {
    store::pairs(&store::read(&store::file(name)))
}

pub fn current() -> Vec<String> {
    let v: Vec<String> = conf("locale.conf").into_iter().filter(|(k, _)| KEYS.contains(&k.as_str())).map(|(k, v)| format!("{k}={v}")).collect();
    if v.is_empty() { vec!["LANG=en_US.UTF-8".into()] } else { v }
}

/// NAME=value pairs checked: known names, plain values. An empty list goes back to American English.
pub fn check(list: &[String]) -> Result<String, String> {
    let mut out = String::new();
    for l in list {
        let (k, v) = l.split_once('=').ok_or(format!("{l} isn't NAME=value"))?;
        if !KEYS.contains(&k) || v.len() > 80 || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.@:-".contains(&b)) {
            return Err(format!("{l} isn't a language setting"));
        }
        if !v.is_empty() {
            out.push_str(&format!("{k}={v}\n"));
        }
    }
    Ok(if out.is_empty() { "LANG=en_US.UTF-8\n".into() } else { out })
}

fn plain(s: &str) -> bool {
    s.len() < 200 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_,:()+-.".contains(&b))
}

fn key(name: &str) -> String {
    conf("vconsole.conf").into_iter().find(|(k, _)| k == name).map(|(_, v)| v).unwrap_or_default()
}

pub struct Locale;

#[interface(name = "org.freedesktop.locale1")]
impl Locale {
    #[zbus(property)]
    fn locale(&self) -> Vec<String> {
        current()
    }
    #[zbus(property, name = "X11Layout")]
    fn x11_layout(&self) -> String {
        key("XKBLAYOUT")
    }
    #[zbus(property, name = "X11Model")]
    fn x11_model(&self) -> String {
        key("XKBMODEL")
    }
    #[zbus(property, name = "X11Variant")]
    fn x11_variant(&self) -> String {
        key("XKBVARIANT")
    }
    #[zbus(property, name = "X11Options")]
    fn x11_options(&self) -> String {
        key("XKBOPTIONS")
    }
    #[zbus(property, name = "VConsoleKeymap")]
    fn vconsole_keymap(&self) -> String {
        key("KEYMAP")
    }
    #[zbus(property, name = "VConsoleKeymapToggle")]
    fn vconsole_keymap_toggle(&self) -> String {
        key("KEYMAP_TOGGLE")
    }

    async fn set_locale(&self, locale: Vec<String>, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        let what = format!("the language: {}", locale.join(" "));
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "org.freedesktop.locale1.set-locale", interactive, false).await?;
            let text = check(&locale).map_err(fdo::Error::InvalidArgs)?;
            store::write(&store::file("locale.conf"), &text).map_err(fdo::Error::Failed)?;
            let _ = self.locale_changed(&em).await;
            Ok(())
        })
        .await
    }

    #[zbus(name = "SetX11Keyboard")]
    #[allow(clippy::too_many_arguments)]
    async fn set_x11_keyboard(&self, layout: String, model: String, variant: String, options: String, _convert: bool, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        let what = format!("the keyboard: {layout} {variant} {options}");
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "org.freedesktop.locale1.set-keyboard", interactive, false).await?;
            if ![&layout, &model, &variant, &options].iter().all(|s| plain(s)) {
                return Err(fdo::Error::InvalidArgs("that isn't a keyboard layout".into()));
            }
            let f = store::file("vconsole.conf");
            let text = store::with(&store::read(&f), &[("XKBLAYOUT", &layout), ("XKBMODEL", &model), ("XKBVARIANT", &variant), ("XKBOPTIONS", &options)]);
            store::write(&f, &text).map_err(fdo::Error::Failed)?;
            let _ = self.x11_layout_changed(&em).await;
            Ok(())
        })
        .await
    }

    #[zbus(name = "SetVConsoleKeyboard")]
    async fn set_vconsole_keyboard(&self, keymap: String, toggle: String, _convert: bool, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let what = format!("the text screens' keyboard: {keymap}");
        crate::told::told(conn, &hdr, what, async {
            auth::check(conn, &hdr, "org.freedesktop.locale1.set-keyboard", interactive, false).await?;
            if !plain(&keymap) || !plain(&toggle) {
                return Err(fdo::Error::InvalidArgs("that isn't a keyboard layout".into()));
            }
            let f = store::file("vconsole.conf");
            store::write(&f, &store::with(&store::read(&f), &[("KEYMAP", &keymap), ("KEYMAP_TOGGLE", &toggle)])).map_err(fdo::Error::Failed)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_language_settings_are_kept() {
        assert_eq!(check(&["LANG=es_US.UTF-8".into(), "LC_TIME=".into()]).unwrap(), "LANG=es_US.UTF-8\n");
        assert_eq!(check(&[]).unwrap(), "LANG=en_US.UTF-8\n");
        assert!(check(&["LD_PRELOAD=/tmp/x".into()]).is_err());
        assert!(check(&["LANG=x\ny".into()]).is_err());
        assert!(check(&["LANG=$(reboot)".into()]).is_err());
    }
}
