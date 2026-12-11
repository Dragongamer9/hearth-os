// Small rules of Hearth Settings' pages (Power, Sound, Bluetooth), kept apart so they can be checked without a screen
// (test_settings_rules.py runs them with node). No Qt here.
.pragma library

// ------------------------------------------------------------------ Power › Plugged in, battery & lid
// What to send hearth-admin lid for one change: the other two actions are the ones already on their way (PENDING,
// the last full set asked for and not yet read back), else the ones read from the PC (LIVE), else logind's defaults.
// Each dropdown sends all three, so a second change made before the first was read back must build on the first
// (bug hunt #101: it built on the old reading and undid the first change).
function lidNext(pending, live, which, value) {
    var base = { battery: "suspend", ac: "suspend", docked: "ignore" };
    var from = pending || live || {};
    var out = {};
    for (var k in base) out[k] = from[k] ? String(from[k]) : base[k];
    if (which in base) out[which] = String(value);
    return out;
}

// ------------------------------------------------------------------ Power › Stop charging at
// The choices for the battery's charge limit, with the limit the battery really has among them: a limit set
// elsewhere (95 %, 75 %) is shown as it is, never rounded to one of Hearth's three (bug hunt #104).
function chargeLimitOptions(limit) {
    var opts = [{ value: 60, label: "60%" }, { value: 80, label: "80%" }, { value: 100, label: "100% (no limit)" }];
    var cur = chargeLimitCurrent(limit);
    if (cur !== 60 && cur !== 80 && cur !== 100) {
        opts.push({ value: cur, label: cur + "% (set outside Hearth)" });
        opts.sort(function (a, b) { return a.value - b.value; });
    }
    return opts;
}
function chargeLimitCurrent(limit) {
    var n = Number(limit);
    return isFinite(n) && n > 0 && n <= 100 ? Math.round(n) : 100;
}

// ------------------------------------------------------------------ Power › Apps keeping it awake
// hearth-powerset status's answer (or null when the helper itself failed, with WHY) → {ok, why, list}. ok false: the
// check didn't work, so the page must not say "Nothing is keeping it awake" (bug hunt #103).
function awakeState(reply, why) {
    if (!reply || typeof reply !== "object")
        return { ok: false, why: why ? String(why) : "Hearth's power helper didn't answer", list: [] };
    if (reply.inhibitorsOk === false)
        return { ok: false, why: String(reply.inhibitorsWhy || "the system didn't say"), list: [] };
    return { ok: true, why: "", list: Array.isArray(reply.inhibitors) ? reply.inhibitors : [] };
}

// ------------------------------------------------------------------ Power › Power mode (hearth-power)
// What hearth-power answered for ARGS (its last line, TEXT) → what the page does: {mode, tdp} to show, an error to
// say, and whether to read the status again. A change that answered nothing or something unreadable is a failed
// change: the page reads the real mode back and says so (bug hunt #105). A failed status read is said, not repeated
// (it would ask again for ever).
function powerReply(args, text) {
    var what = args && args.length ? String(args[0]) : "status";
    var line = String(text || "").trim().split("\n").pop() || "";
    // unknown: the status couldn't be read, so no mode is shown as picked (it can't tell which is on).
    var out = { mode: null, tdp: null, error: "", again: false, unknown: false };
    if (line.indexOf("error: ") === 0) {
        out.error = line.slice(7);
        out.again = what !== "status";
        out.unknown = what === "status";
        return out;
    }
    var r = null;
    try { r = JSON.parse(line); } catch (e) { r = null; }
    if (!r || typeof r !== "object") {
        out.error = what === "status" ? "Couldn't read the power mode (Hearth's power helper didn't answer)"
            : what === "tdp" ? "Couldn't change the power limit (Hearth's power helper didn't answer)"
            : "Couldn't change the power mode (Hearth's power helper didn't answer)";
        out.again = what !== "status";
        out.unknown = what === "status";
        return out;
    }
    if (r.mode) out.mode = r.mode;
    if (r.tdp) out.tdp = r.tdp;
    out.again = what !== "status" && (!r.mode || !r.tdp);
    return out;
}

// ------------------------------------------------------------------ Sound › Apps' sound
// The device an app's stream is linked to right now (PwNodeLinkTracker's linkGroups for that stream): a player's
// link goes to the output (its target), a recorder's comes from the microphone (its source). null: not linked.
function linkedPeer(groups, node, recording) {
    var g = groups || [];
    for (var i = 0; i < g.length; i++) {
        var l = g[i];
        if (!l) continue;
        var peer = recording ? l.source : l.target;
        if (peer && peer !== node) return peer;
    }
    return null;
}
// What "Plays on" names: the output the app really plays on (LIVE, a name), else the one a move was confirmed to,
// else the output in use (bug hunt #106).
function shownOut(live, confirmed, deflt) { return live || confirmed || deflt || ""; }
// What "Records from" has picked ("" = The default microphone): the microphone the app really records from (#107).
// The default one shows as "The default microphone" unless it was picked by name.
function shownMic(live, confirmed, deflt) {
    if (live) return live === deflt && !confirmed ? "" : live;
    return confirmed || "";
}

// ------------------------------------------------------------------ Bluetooth › Look for devices
// The look itself (sh -c): bluetoothctl's own words kept under #@scan with its exit code, then the devices it knows.
// The Rust Settings app runs the same (cats/bt.rs SCAN).
var BT_SCAN = "s=$(bluetoothctl --timeout 12 scan on 2>&1); c=$?; echo \"#@scan $c\"; printf '%s\\n' \"$s\" | grep -E 'Discovery started|Discovering: yes|Failed to start discovery|org[.]bluez[.]Error|No default controller' | tail -n 5; echo '#@list'; bluetoothctl --timeout 5 devices";
// The look's output: "#@scan <exit code>", what bluetoothctl said, "#@list", the devices it knows. failed is why
// discovery didn't run ("" when it did): BlueZ's own words, or the exit code when it said nothing (bug hunt #121).
function btScan(text) {
    var t = String(text || "");
    var at = t.indexOf("#@list");
    var head = at >= 0 ? t.slice(0, at) : t;
    var list = at >= 0 ? t.slice(at + 6) : "";
    var m = head.match(/#@scan (-?\d+)/);
    var code = m ? parseInt(m[1], 10) : 0;
    var lines = head.split("\n").map(function (l) { return l.replace(/\x1b\[[0-9;]*m/g, "").trim(); });
    var why = "";
    for (var i = 0; i < lines.length; i++) {
        var l = lines[i];
        if (/Failed to start discovery|org\.bluez\.Error|No default controller available/i.test(l)) { why = l.replace(/^\[[^\]]*\]#?\s*/, ""); break; }
    }
    var started = lines.some(function (l) { return /Discovery started|Discovering: yes/.test(l); });
    if (!why && code !== 0 && !started) why = "bluetoothctl stopped before it could look (code " + code + ")";
    return { failed: why, list: list };
}
