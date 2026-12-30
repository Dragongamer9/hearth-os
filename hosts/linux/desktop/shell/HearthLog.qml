pragma Singleton

// What happens in Mantel, for the one log of Hearth from scratch (os-bases/scratch/LOGS.md): notices word for word, what was pressed and
// changed in Hearth's own pages, and whether it worked. It's said in Mantel's own output, where hearth-session finds it and hands it in
// (`HEARTH-LOG {…}`; log/src/follow.rs): no program is started, nothing waits for it. On Hearth for Debian it's a few lines more in Mantel's
// output, which is all it is there. Never what somebody typed, their files' or networks' names, or what's in a notification of another app
// (hearth-log.js). Nothing here may ever break what it tells about.
import QtQuick
import Quickshell
import "hearth-log.js" as L

Singleton {
    id: root
    // level: "" | "warn" | "error"; how: how it ended; ms: how long it took
    function say(what, how, level, ms) {
        try {
            const o = { w: String(what) };
            if (how) o.e = L.words(how);
            if (level) o.l = level;
            if (ms !== undefined) o.d = Math.round(ms);
            console.info("HEARTH-LOG " + JSON.stringify(o));
        } catch (e) {}
    }
    function page() { try { return SettingsNav.settingsApp && SettingsNav.settingsApp.shown ? SettingsNav.settingsApp.page : ""; } catch (e) { return ""; } }

    function toast(text) { say("a message on the screen: " + L.words(text), "", /couldn't|can't|didn't|isn't|failed|error/i.test(text) ? "warn" : ""); }
    // Hearth's own notifications word for word (not which vault); of another app's only whose it is, and what became of it.
    function notice(app, title, body, critical, how) {
        const own = L.own(app);
        say("a notification from " + L.short(app || "an app", 60) + (own ? ": " + L.words(title) + (body && !/vault/i.test(title) ? " · " + L.words(body) : "") : ""), how, own && critical ? "warn" : "");
    }
    function asks(title, message) { say("asks: " + L.words(title) + (message ? " · " + L.words(message) : "")); }
    function answered(title, what) { say("answered: " + L.words(title), what); }
    function opened(p) { say("Settings opened: " + L.short(p || "home", 40)); }
    function button(text) { say(L.button(text, page())); }
    function pressed(title) { say(L.row(title, page())); }
    function picked(title, value) { say(L.picked(title, value, page())); }
    function saved(key, before, now) { try { say(L.setting(key, before, now)); } catch (e) {} }
    function did(helper, args, err, ms) { say(L.asked(helper, args), err || "done", err ? "error" : "", ms); }
}
