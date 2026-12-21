// Hearth Settings › Hearth › AI › Model storage (docs/MODEL-STORAGE.md; the owner, Dec 20, 2026: "self host all the AI
// models"): your own copy of every AI model Hearth downloads, in your own private Cloudflare R2 bucket. Every AI part
// (Hearth Forge, Colibri, AI pictures' video, Ollama, Voice Studio, Hearth Listen) asks it first and checks each file
// against the hash its source published; when R2 can't help (not set up, down, wrong key, not there yet) the file comes
// from its source as before, and this page says why (red flags 20 and 22).
// Connected is checked live each time the page opens (hearth_model_store.py status: a listing of your bucket, red
// flag 18). Your Access Key ID and Secret go to the helper on its stdin and into the system's password store, never a
// file. Endpoint and bucket, and Keep uploading (off until you turn it on), are model-storage.json's (only the key you
// change). Opening this page writes nothing. The Rust Settings app's cats/models.rs is the same page.
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Model storage"
    property var st: null
    property string msg: ""
    property bool bad: false
    property bool editing: false
    property bool loading: true
    readonly property bool setUp: !!st && st.setUp
    readonly property bool conn: !!st && st.connected
    readonly property var up: st && st.upload ? st.upload : null
    readonly property bool uploading: !!up && up.running === true
    function say(t, b) { msg = t; bad = !!b; }
    function gb(b) { const g = (b || 0) / 1e9; return g >= 100 ? Math.round(g) + " GB" : g >= 1 ? g.toFixed(1) + " GB" : Math.round((b || 0) / 1e6) + " MB"; }
    function shortEp(e) { const h = (e || "").replace(/^https?:\/\//, ""); const i = h.indexOf("."); return i > 10 ? h.slice(0, 6) + "…" + h.slice(i) : h; }
    function usd(v) { return "$" + (v || 0).toFixed(2); }
    function refresh() { job.run(["status"], r => { page.st = r; page.loading = false; if (!r.setUp) page.editing = true; }, e => { page.loading = false; page.say(e, true); }); }
    function act(args, ok) { aj.run(args, r => { if (ok) page.say(ok); page.refresh(); }, e => { page.say(e, true); page.refresh(); }); }
    function connect() {
        const v = { endpoint: endpoint.text.trim(), bucket: bucket.text.trim() || "hearth-models", accessKeyId: access.text.trim(), secretAccessKey: secret.text.trim() };
        aj.run(["connect"], r => {
            access.text = ""; secret.text = "";
            if (r.ok) { page.editing = false; page.say("Connected ✓ Your key is in the system's password store"); }
            else page.say("Saved, but it didn't connect: " + r.why + ". Fix it and press Connect again", true);
            page.refresh();
        }, e => page.say(e, true), JSON.stringify(v), "Connecting…");
    }
    Component.onCompleted: refresh()
    Timer { interval: 3000; running: page.visible && (page.uploading || (!!page.st && !!page.st.restore && page.st.restore.running === true)); repeat: true; onTriggered: if (!job.busy) page.refresh() }
    SetJob { id: job; helper: "hearth_model_store.py" }
    SetJob { id: aj; helper: "hearth_model_store.py" }

    Text {
        Layout.fillWidth: true
        Layout.bottomMargin: 8
        text: "Your own copy of every AI model Hearth downloads, in your own private Cloudflare R2 bucket. Hearth's AI asks your bucket first, so models come back fast and stay there even if a maker takes them down. Every file is still checked against the hash its maker published, and when your bucket can't help, it comes from its maker as before."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.WordWrap
    }

    // ---------------------------------------------------------------- right now (checked live)
    SetHeader { text: "Right now" }
    SetRow {
        visible: page.loading
        icon: "sync"; chevron: false; interactive: false
        title: "Checking your bucket…"
    }
    SetRow {
        visible: !page.loading && !!page.st
        icon: page.conn ? "check" : page.setUp ? "warn" : "drive"
        chevron: false; interactive: page.setUp && !page.conn
        title: page.conn ? "Connected to " + page.st.bucket : page.setUp ? "Not connected" : "Not set up"
        chip: page.conn ? "Connected" : page.setUp ? "Using the original sources" : "Off"
        chipKind: page.conn ? "ok" : page.setUp ? "warn" : "off"
        sub: !page.st ? "" : page.conn ? page.shortEp(page.st.endpoint) + " · key " + page.st.keyHint : page.st.why
        value: page.setUp && !page.conn ? "Try again" : ""
        onActivated: if (page.setUp && !page.conn) page.refresh()
    }
    SetRow {
        visible: page.conn
        icon: "drive"; chevron: false; interactive: false
        title: page.st && page.st.stored ? page.gb(page.st.stored.bytes) + " stored · " + page.st.stored.objects + " files" : ""
        sub: !page.st || !page.st.stored ? "" : "About " + page.usd(page.st.stored.costMonth) + " a month (" + page.usd(page.st.pricePerGbMonth * 1000 / 1000) + " per GB after the first " + page.st.freeGb
             + " GB, which are free; downloads from R2 cost nothing). From March 15, 2027 Cloudflare charges " + page.usd(page.st.pricePerGbMonth2027) + " per GB: about " + page.usd(page.st.stored.costMonth2027) + " a month"
    }

    // ---------------------------------------------------------------- your bucket
    SetHeader { text: "Use my Cloudflare R2" }
    SetRow {
        visible: page.setUp && !page.editing
        icon: "key"; title: "Endpoint, bucket and key"
        sub: page.st ? page.shortEp(page.st.endpoint) + " · " + page.st.bucket + (page.st.keyHint ? " · key " + page.st.keyHint : "") : ""
        value: "Change"
        onActivated: { page.editing = true; endpoint.text = page.st.endpoint; bucket.text = page.st.bucket; }
    }
    ColumnLayout {
        visible: page.editing
        Layout.fillWidth: true
        spacing: 8
        Text {
            Layout.fillWidth: true
            text: "In Cloudflare: R2 › your bucket (private) › Settings › S3 API shows the endpoint. R2 › Manage API tokens › Create an Object Read & Write token for that bucket shows the Access Key ID and Secret once. They're kept in the system's password store, never in a file."
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
        }
        SetField { id: endpoint; placeholder: "Endpoint: https://<account id>.r2.cloudflarestorage.com" }
        SetField { id: bucket; placeholder: "Bucket (hearth-models)"; text: "hearth-models" }
        SetField { id: access; placeholder: page.setUp ? "Access Key ID (leave empty to keep yours)" : "Access Key ID" }
        SetField { id: secret; placeholder: page.setUp ? "Secret Access Key (leave empty to keep yours)" : "Secret Access Key"; secret: true; onSubmitted: page.connect() }
        RowLayout {
            spacing: 10
            SetButton { text: aj.busy ? "Connecting…" : "Connect"; primary: true; enabled: !aj.busy && endpoint.text.trim() !== ""; onActivated: page.connect() }
            SetButton { visible: page.setUp; ghost: true; text: "Cancel"; onActivated: page.editing = false }
        }
    }
    SetRow {
        visible: page.setUp
        icon: "sync"; title: "Test"
        sub: "Checks your bucket can be reached with your key, right now"
        value: aj.busy ? "…" : "Test"
        onActivated: aj.run(["test"], r => page.say(r.ok ? r.why + " ✓" : r.why, !r.ok), e => page.say(e, true))
    }
    SetRow {
        visible: page.setUp
        icon: "trash"; danger: true; title: "Remove"
        sub: "Forgets the endpoint and your key on this PC. Your bucket and everything in it stay as they are"
        value: "Remove"
        onActivated: page.act(["remove"], "Removed: every model comes from its own source again")
    }

    // ---------------------------------------------------------------- uploads
    SetHeader { text: "Uploads" }
    SetRow {
        icon: "update"
        interactive: page.conn && !page.uploading
        title: page.uploading ? (page.up.waiting ? "Waiting while you play…" : "Uploading… " + page.gb(page.up.done) + " of " + page.gb(page.up.total))
                              : "Upload what this PC has"
        sub: !page.conn ? "Connect your bucket first"
             : page.uploading ? (page.up.current || "") + " · " + (page.up.sent || 0) + " of " + (page.up.files || 0) + " files · waits while a game runs; stopping keeps what was sent"
             : page.st.local.missing ? page.st.local.missing + " model files (" + page.gb(page.st.local.missingBytes) + ") aren't in your bucket yet. Afterwards about " + page.usd(page.st.afterUpload.costMonth) + " a month ("
                                       + page.usd(page.st.afterUpload.costMonth2027) + " from March 15, 2027)" + (page.st.ollama ? ". Ollama's " + page.st.ollama + " models are got again from ollama.com to send them (Ollama keeps its own files where only it can read them)" : "")
             : "Everything on this PC is in your bucket ✓" + (page.up && page.up.error ? " · Last time: " + page.up.error : "")
        value: page.uploading ? "Stop" : page.conn ? "Upload" : ""
        onActivated: page.uploading ? page.act(["upload-stop"], "Stopping: what was sent stays") : page.conn ? page.act(["upload-all"], "Uploading in the background: you can close Settings") : null
    }
    Rectangle {
        visible: page.uploading && page.up.total > 0
        Layout.fillWidth: true; implicitHeight: 6; radius: 3; color: Theme.line
        Rectangle { width: parent.width * Math.min(1, page.up ? page.up.done / Math.max(1, page.up.total) : 0); height: parent.height; radius: 3; color: Theme.accent }
    }
    // Your picture models: what you put in ComfyUI's models folders yourself (Hearth Imagine, Hearth Forge), kept under
    // their own SHA-256; Put them on this PC brings back the ones that aren't here, each checked
    SetRow {
        readonly property var pics: page.st && page.st.pictures ? page.st.pictures : null
        readonly property var rs: page.st && page.st.restore ? page.st.restore : null
        icon: "image"
        interactive: page.conn && !!pics && pics.notHere > 0 && !(rs && rs.running)
        title: "Your picture models"
        sub: !page.conn || !pics ? "Connect your bucket first"
             : rs && rs.running ? "Putting them on this PC… " + page.gb(rs.done) + " of " + page.gb(rs.total) + " · " + (rs.current || "")
             : pics.notHere > 0 ? pics.inBucket + " in your bucket (" + page.gb(pics.bytes) + "); " + pics.notHere + " aren't on this PC (" + page.gb(pics.notHereBytes) + "). Each comes back checked against its own SHA-256"
             : pics.here + " on this PC, " + pics.inBucket + " in your bucket. What you put in ComfyUI's models folders (checkpoints, LoRAs, VAEs, upscalers, ControlNets…) goes up with Upload what this PC has"
        value: interactive ? "Put them on this PC" : ""
        onActivated: if (interactive) page.act(["pictures-restore"], "Putting your picture models on this PC in the background ✓")
    }
    SetSwitch {
        icon: "sync"; title: "Keep uploading new ones"
        sub: !page.conn ? "Connect your bucket first" : "Each model you get from now on is sent to your bucket after it's downloaded (in the background, waiting while you play)"
        enabled: page.conn
        checked: !!page.st && page.st.keepUploading
        onToggled: v => page.act(["set", "keepUploading", v ? "on" : "off"], v ? "New models go to your bucket ✓" : "New models stay on this PC only")
    }
    SetRow {
        visible: !!page.st && page.st.fallbacks.length > 0
        icon: "info"; chevron: false; interactive: false
        title: "When your bucket couldn't help"
        sub: page.st ? page.st.fallbacks.map(f => f.key.split("/").slice(-1)[0] + ": " + f.why).join(" · ") : ""
    }
    SetRow {
        visible: page.msg !== ""
        icon: page.bad ? "warn" : "check"; chevron: false; interactive: page.bad
        title: page.msg
        value: page.bad ? "Try again" : ""
        onActivated: { page.msg = ""; page.refresh(); }
    }
}
