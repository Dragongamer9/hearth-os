// Hearth Settings › Home server › Services (docs/HOME-SERVER.md): optional apps this PC runs for your devices, each off
// until you turn it on: the media server (Jellyfin; also your photo library), Files on the web, the AI service (its own
// page), Remote play, folder sync and the game archive. Apps that aren't in Debian are downloaded only when you ask,
// from their makers' releases, checked against the SHA-256 they publish. Each is reachable only on your home network
// or through Tailscale, as you choose (the AI service: Tailscale or this PC only), with a status and an Open link.
// AI pictures (ComfyUI, on the graphics card) and AI voices (Kokoro-FastAPI, on the CPU) are always shown here: your own
// user services, installed only when you ask, Your devices and this PC only; your own copies can be taken over and given back.
// Voice Studio (hearth-voice-studio) is Hearth's own voice studio and the main voices entry: speak, clone, design,
// transcribe, audiobooks, video dubbing and an OpenAI-compatible speech API, behind its PIN (or Server mode's) and a key.
// Kokoro stays as the fast voice on the CPU for anyone who uses it (Voice Studio lists its voices too).
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Services"
    property var sv: null
    property var st: null
    property string msg: ""
    property bool bad: false
    property bool pwOpen: false
    readonly property var cfg: st ? st.settings : null
    readonly property var media: sv ? sv.media : null
    readonly property var web: sv ? sv.web : null
    readonly property var ai: sv ? sv.ai : null
    readonly property var pic: sv ? sv.pictures : null
    readonly property var voi: sv ? sv.voices : null
    readonly property var vs: sv ? sv.studio : null
    property bool vsPinOpen: false
    property int studioRm: 0
    readonly property bool picOwnerRuns: !!pic && !!pic.owner && (pic.owner.active || pic.owner.enabled) && !pic.takenOver
    property int modelsRm: 0
    readonly property bool aiShown: !!st && !!st.seen && !!st.seen.commandCenter && (st.seen.commandCenter.shown || (!!ai && (ai.on || ai.installed)))
    function say(t, b) { msg = t; bad = !!b; }
    function refresh() {
        job.run(["services"], r => page.sv = r, e => page.sv = { error: e });
        job.run(["status"], r => page.st = r, () => {});
    }
    function set(k, v, ok) { act.run(["set", k, v], () => { if (ok) page.say(ok); page.refresh(); }, e => { page.say(e, true); page.refresh(); }); }
    function openUrl(u) { Quickshell.execDetached(["xdg-open", u]); }
    function copyUrl(u) { Quickshell.execDetached(["wl-copy", u]); page.say("Copied " + u); }
    function showPath(p) { Quickshell.execDetached(["python3", decodeURIComponent(Qt.resolvedUrl("hearth-portal").toString().replace(/^file:\/\//, "")), "show", p]); }
    function appLine(a, label) {
        if (!a) return "";
        if (a.installing) return "Downloading " + label + "… " + (a.progress || 0) + "%";
        if (a.error) return "Didn't install: " + a.error;
        if (!a.installed) return "Not installed yet";
        if (!a.on) return "Off · " + label + " " + (a.version || "");
        if (a.paused) return "Paused while you play";
        if (a.failing) return "On, but failing to start: " + (a.failReason || "it stopped");
        return (a.active ? "Running" : "Starting…") + " · " + label + " " + (a.version || "");
    }
    function cap(t) { return t ? t.charAt(0).toUpperCase() + t.slice(1) : ""; }
    // Try again / Show log for a service that's on but failing to start (hearth-home-server svc-fix / svc-log).
    property var svcLog: ({})
    function fixSvc(id, label) { act.run(["svc-fix", id], r => { page.say((r && r.note) || (label + " is running again ✓")); page.refresh(); }, e => { page.say(e, true); page.refresh(); }); }
    function showLog(id) { act.run(["svc-log", id], r => { const l = Object.assign({}, page.svcLog); l[id] = (r.lines || []).slice(-8).join("\n") || "Nothing in the log yet"; page.svcLog = l; }, e => { const l = Object.assign({}, page.svcLog); l[id] = e; page.svcLog = l; }); }
    Component.onCompleted: refresh()
    onVisibleChanged: if (!visible) { modelsRm = 0; studioRm = 0; }
    onPwOpenChanged: if (pwOpen) webX.open = true
    Timer { interval: 4000; running: page.visible; repeat: true; onTriggered: if (!job.busy && !act.busy) page.refresh() }
    SetJob { id: job; helper: "hearth-home-server" }
    SetJob { id: act; helper: "hearth-home-server" }

    Text {
        Layout.fillWidth: true
        Layout.bottomMargin: 4
        text: "Optional apps this PC runs for your devices. Each one is off until you turn it on, and can pause in Game Mode. Apps that don't come with Hearth OS are downloaded only when you ask, from their makers, and checked before they're installed."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }

    // ---------------------------------------------------------------- media & files: the media server (Jellyfin), files on the web
    SetHeader { text: "Media & files" }
    SetRow {
        boxed: true
        visible: !!page.media && !page.media.installed
        icon: "film"; title: page.media && page.media.installing ? "Installing Jellyfin…" : "Install the media server (Jellyfin)"
        sub: page.media && page.media.installing ? page.appLine(page.media, "Jellyfin")
             : (page.media && page.media.error ? "Didn't install: " + page.media.error + ". Try again. " : "")
               + "Stream your movies, shows, music and photos to TVs, phones and Hearth devices. About 200 MB from jellyfin.org, its checksum checked"
        onActivated: if (page.media && !page.media.installing) act.run(["app-install", "jellyfin"], () => { page.say("Downloading Jellyfin…"); page.refresh(); }, e => page.say(e, true))
    }
    SetSwitch {
        boxed: true
        visible: !!page.media && page.media.installed
        icon: "film"; title: "Media server"
        sub: page.appLine(page.media, "Jellyfin") + ". Jellyfin: your movies, shows, music and photos on TVs, phones and Hearth devices"
        chip: page.media && page.media.on ? (page.media.active ? "Running" : page.media.paused ? "Paused" : page.media.failing ? "Not running" : "Starting") : "Off"
        chipKind: page.media && page.media.on && page.media.active ? "ok" : page.media && page.media.on && page.media.failing ? "warn" : "off"
        value: page.media && page.media.on ? (page.cfg && page.cfg.tsOnly || page.media.reach === "tailscale" ? "Your devices only" : "Home and your devices") : ""
        checked: !!page.media && page.media.on
        onToggled: v => page.set("mediaOn", v ? "on" : "off", v ? "Media server on: open it to add your shared folders as libraries" : "Media server off")
    }
    SetRow {
        boxed: true
        visible: !!page.media && page.media.installed && page.media.on && !!page.media.failing
        icon: "warn"; title: "The media server is on, but failing to start"
        sub: page.cap(page.media ? page.media.failReason : "") + ". Try again loads its settings again and starts it; Show log says what it printed"
        value: "Try again"
        onActivated: page.fixSvc("jellyfin", "The media server")
    }
    SetRow {
        boxed: true
        visible: !!page.media && page.media.installed && page.media.on && !!page.media.failing
        icon: "file"; title: "Show log"
        sub: page.svcLog.jellyfin || "The last lines it printed"
        value: "Show"
        onActivated: page.showLog("jellyfin")
    }
    SetRow {
        boxed: true
        visible: !!page.media && page.media.installed && page.media.on && !!page.media.hearthUrl
        icon: "link"; title: "The media server on Hearth Link"
        sub: (page.media ? page.media.hearthUrl : "") + " · from your paired devices, at home or away"
        value: "Copy"
        onActivated: page.copyUrl(page.media.hearthUrl)
    }
    SetRow {
        boxed: true
        visible: !!page.media && page.media.installed && page.media.on && !!page.media.hearthUrl
        icon: "open"; title: "Open"
        sub: page.media ? page.media.hearthUrl : ""
        onActivated: page.openUrl(page.media.hearthUrl)
    }
    SetExpander {
        visible: !!page.media && page.media.installed
        icon: "gear"; title: "Media server: reach, pause, open"; sub: "Who can reach it, pausing for games, opening it, your photo library"
        anchor: "media"
        SetChoice {
            visible: !!page.media && page.media.installed && page.media.on
            title: "Reachable"
            sub: page.cfg && page.cfg.tsOnly ? "Only your devices for everything (Tailscale page)" : "Home network: your TVs find it. Your devices only: just your own devices, anywhere"
            options: [{ value: "home", label: "Home network and your devices", disabled: !!page.cfg && page.cfg.tsOnly }, { value: "tailscale", label: "Your devices only" }]
            current: page.cfg && page.cfg.tsOnly ? "tailscale" : (page.media ? page.media.reach : "home")
            onChosen: v => page.set("mediaReach", v)
        }
        SetSwitch {
            visible: !!page.media && page.media.installed && page.media.on
            icon: "pad"; title: "Pause in Game Mode"
            sub: "Stops the media server while Game Mode or a game runs (with Light mode on), and starts it again after. Off: people can keep watching while you play"
            checked: !!page.media && page.media.pause
            onToggled: v => page.set("mediaPause", v ? "on" : "off")
        }
        Repeater {
            model: page.media && page.media.on && page.media.installed ? page.media.urls : []
            delegate: SetRow {
                required property var modelData
                required property int index
                icon: "open"; title: index === 0 ? "Open the media server" : "Open"
                sub: modelData + (modelData.indexOf("localhost") >= 0 ? " (on this PC)" : modelData.indexOf(".ts.net") >= 0 ? " (through Tailscale)" : modelData.indexOf(".hearth:") >= 0 ? " (through Hearth Link)" : " (home network)")
                onActivated: page.openUrl(modelData)
            }
        }
        SetRow { chevron: true;
            visible: !!page.media && page.media.installed
            icon: "folder"; title: "Photo library"
            sub: "Your photos open in Jellyfin too: in its first steps (or Dashboard › Libraries) add your Photos folder as a \"Photos\" library. Phone photos get here with Backups & sync › Phone photos"
            onActivated: SettingsNav.openPage("hs-backups")
        }
        SetRow {
            visible: !!page.media && page.media.installed && !page.media.on
            icon: "trash"; title: "Remove Jellyfin"
            sub: "The app goes; your libraries and its settings (in /var/lib/hearth/jellyfin) stay"
            onActivated: act.run(["app-remove", "jellyfin"], () => { page.say("Jellyfin removed. Its data stays"); page.refresh(); }, e => page.say(e, true))
        }
    }

    SetSwitch {
        boxed: true
        visible: !!page.web
        icon: "globe"; title: "Files on the web"
        sub: page.web && page.web.on ? (page.web.active ? "On: your shared folders in any web browser, read only, with your user name (" + (page.st ? page.st.user : "") + ") and web password" : "Starting…")
             : "Open your shared folders in a web browser on any of your devices, read only, with a password"
        chip: page.web && page.web.on ? (page.web.active ? "Running" : "Starting") : "Off"
        chipKind: page.web && page.web.on && page.web.active ? "ok" : "off"
        checked: !!page.web && page.web.on
        onToggled: v => { page.set("webOn", v ? "on" : "off"); if (v && page.web && !page.web.pwSet) page.pwOpen = true; }
    }
    SetExpander {
        id: webX
        visible: !!page.web && page.web.on
        icon: "gear"; title: "Files on the web: password, reach, open"; sub: "Its web password, who can reach it (also share links and the drop-off)"
        anchor: "web"
        SetRow {
            visible: !!page.web && page.web.on
            icon: "lock"; title: page.web && page.web.pwSet ? "Change the web password" : "Set a web password"
            sub: page.web && page.web.pwSet ? "Set. Only its hash is kept on this PC" : "Needed before it opens: at least 8 characters"
            onActivated: page.pwOpen = !page.pwOpen
        }
        SetField {
            visible: page.pwOpen
            secret: true
            Layout.leftMargin: 56; Layout.rightMargin: 18; Layout.topMargin: 6; Layout.bottomMargin: 6
            placeholder: "A web password (at least 8 characters), then Enter"
            onSubmitted: t => {
                if (t.length < 8) { page.say("Use at least 8 characters", true); return; }
                act.run(["web-password"], () => { page.say("Web password set ✓"); page.pwOpen = false; page.refresh(); }, e => page.say(e, true), t);
                text = "";
            }
        }
        SetChoice {
            visible: !!page.web && page.web.on
            title: "Reachable (also share links and the drop-off)"
            options: [{ value: "tailscale", label: "Your devices only" }, { value: "home", label: "Home network and your devices", disabled: !!page.cfg && page.cfg.tsOnly }]
            current: page.cfg && page.cfg.tsOnly ? "tailscale" : (page.web ? page.web.reach : "tailscale")
            onChosen: v => page.set("webReach", v)
        }
        Repeater {
            model: page.web && page.web.on ? page.web.urls : []
            delegate: SetRow {
                required property var modelData
                icon: "open"; title: "Open"; sub: modelData
                onActivated: page.openUrl(modelData)
            }
        }
        SetRow {
            visible: !!page.web && page.web.on && page.web.urls.length === 0
            icon: "globe"; chevron: false; interactive: false; title: "Waiting for Tailscale"
            sub: "Turn on Tailscale and sign in (Tailscale page), or pick Home network"
        }
    }


    // ---------------------------------------------------------------- AI on this PC: pictures (ComfyUI), voices (Kokoro), chat (its own page)
    // AI pictures and AI voices are always shown here.
    SetHeader { text: "AI on this PC" }
    SetRow {
        boxed: true
        visible: !!page.pic && page.pic.installing
        icon: "image"; chevron: false; interactive: false
        title: "Installing ComfyUI… " + (page.pic ? page.pic.progress || 0 : 0) + "%"
        sub: page.pic ? (page.pic.step || "starting") + ". It keeps going if you leave this page" : ""
    }
    SetRow {
        boxed: true
        visible: page.picOwnerRuns
        icon: "image"; title: "Take over your own ComfyUI"
        sub: "Your ComfyUI in ~/ComfyUI runs from your own script (comfyui.service" + (page.pic && page.pic.owner.active ? ", running now" : "") + "). Take it over: Hearth runs the same folder and models, your devices only, and stops it while you play. Your service is switched off, never deleted; Give it back undoes this"
        value: "Take over"
        onActivated: act.run(["pictures-takeover"], r => { page.say(r.note || "Hearth runs your ComfyUI now"); page.refresh(); }, e => page.say(e, true))
    }
    SetRow {
        boxed: true
        badge: "New"
        visible: !!page.pic && !page.pic.installed && !page.pic.installing && !page.picOwnerRuns
        icon: "image"; title: page.pic && page.pic.existing ? "Use your ComfyUI (~/ComfyUI)" : "Install AI pictures (ComfyUI)"
        sub: (page.pic && page.pic.error ? "Didn't install: " + page.pic.error + ". Try again. " : "")
             + (page.pic && page.pic.existing ? "Hearth finishes what's missing (its Python environment, PyTorch for CUDA 12.8) and leaves your files and models where they are"
                : "Make pictures on the RTX graphics card from your other devices. ComfyUI " + (page.pic ? page.pic.tag : "") + " from GitHub (its release checked), PyTorch for CUDA 12.8 from pytorch.org and what ComfyUI needs: about 10 GB, into ~/ComfyUI. No models are downloaded")
             + (page.pic && !page.pic.git ? ". Needs git and Python's venv (the next Hearth OS update brings them)" : "")
        onActivated: act.run(["pictures-install"], () => { page.say("Installing ComfyUI… it takes a while (PyTorch is a few GB)"); page.refresh(); }, e => page.say(e, true))
    }
    SetSwitch {
        boxed: true
        visible: !!page.pic && page.pic.installed
        icon: "image"; title: "AI pictures"
        sub: !page.pic ? "" : !page.pic.on ? "Off · ComfyUI " + (page.pic.version || "") + " is installed in ~/ComfyUI"
             : page.pic.paused ? "Stopped while you play (Light mode); it starts again after"
             : page.pic.active ? (page.pic.healthy ? "Running · " + (page.pic.device || "ComfyUI " + page.pic.version) : "Starting… (ComfyUI takes a moment to load)")
             : "Starting…"
        chip: page.pic && page.pic.on ? (page.pic.paused ? "Paused" : page.pic.active && page.pic.healthy ? "Running" : "Starting") : "Off"
        chipKind: page.pic && page.pic.on && page.pic.active && page.pic.healthy ? "ok" : "off"
        value: page.pic && page.pic.on ? "Your devices only" : ""
        checked: !!page.pic && page.pic.on
        onToggled: v => page.set("picturesOn", v ? "on" : "off", v ? "AI pictures on: only your devices (the Hearth network), and this PC" : "AI pictures off")
    }
    SetRow {
        boxed: true
        visible: !!page.pic && page.pic.installed && page.pic.on && !!page.pic.hearthUrl
        icon: "link"; title: "AI pictures (ComfyUI) on Hearth Link"
        sub: (page.pic ? page.pic.hearthUrl : "") + " · from your paired devices, at home or away"
        value: "Copy"
        onActivated: page.copyUrl(page.pic.hearthUrl)
    }
    SetRow {
        boxed: true
        visible: !!page.pic && page.pic.installed && page.pic.on && !!page.pic.hearthUrl
        icon: "open"; title: "Open"
        sub: page.pic ? page.pic.hearthUrl : ""
        onActivated: page.openUrl(page.pic.hearthUrl)
    }
    SetExpander {
        visible: !!page.pic && page.pic.installed
        icon: "gear"; title: "AI pictures: open, models, while you play"; sub: "Who can reach it, opening ComfyUI, the models folder, updating and removing it"
        anchor: "pictures"
        SetRow {
            visible: !!page.pic && page.pic.installed && page.pic.on
            icon: "lock"; chevron: false; interactive: false; title: "Who can reach it"
            sub: "Your devices (the Hearth network), and this PC. Never your home network: ComfyUI listens only on this PC" + (page.pic && page.pic.listen.length > 1 ? " and " + page.pic.listen[1] : page.pic && page.pic.listen.length === 1 ? " (the Hearth network wasn't up when it started: turn it off and on again once it is)" : " and its Hearth network address") + ", and Hearth's firewall rule lets only your devices reach port 8188. ComfyUI has no password, so it stays this way"
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && page.pic.on
            icon: "open"; title: "Open ComfyUI"
            sub: page.pic && page.pic.url ? page.pic.url + " (from your devices) · on this PC: " + page.pic.local : "On this PC: " + (page.pic ? page.pic.local : "") + ". Turn on the Hearth network (Settings › Hearth network) for your other devices"
            onActivated: page.openUrl(page.pic && page.pic.url ? page.pic.url : page.pic.local)
        }
        SetRow {
            visible: !!page.pic && page.pic.installed
            icon: "folder"; title: "Models folder"
            sub: (page.pic && page.pic.modelFiles.length ? page.pic.modelFiles.length + (page.pic.modelFiles.length === 1 ? " model: " : " models: ") + page.pic.modelFiles.slice(0, 3).join(", ") + (page.pic.modelFiles.length > 3 ? "…" : "") + ". "
                  : "No models yet. ") + "Put checkpoints (.safetensors) in ~/ComfyUI/models/checkpoints and pick one in ComfyUI's Load Checkpoint box. Hearth never downloads models"
            onActivated: if (page.pic) page.showPath(page.pic.models)
        }
        // AI video (Hearth OS 1.7): Wan 2.2 for this ComfyUI, sized by the graphics card, checked by sha256, only when asked.
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.video && page.pic.video.installing
            icon: "film"; chevron: false; interactive: false
            title: "Getting Wan 2.2 video… " + (page.pic && page.pic.video ? page.pic.video.progress || 0 : 0) + "%"
            sub: page.pic && page.pic.video ? (page.pic.video.step || "starting") + ". It carries on where it stopped if it's interrupted" : ""
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.video && !page.pic.video.installing && !page.pic.video.installed
            icon: "film"; badge: "New"
            title: "Add video (Wan 2.2)"
            sub: (page.pic && page.pic.video && page.pic.video.error ? "Didn't finish: " + page.pic.video.error + ". " : "")
                 + "Text to video and picture to video in ComfyUI: the GGUF loader and Wan 2.2 14B, sized for this graphics card (12 GB or more: the bigger files, 8 to 11 GB: smaller ones; under 8 GB it won't fit). About 45 GB, each file checked before it's used. Nothing starts by itself"
            onActivated: act.run(["video-install"], () => { page.say("Getting Wan 2.2… it's a big download"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.video && !page.pic.video.installing && !page.pic.video.installed
            icon: "image"
            title: "Add only picture to video (Wan 2.2)"
            sub: "The same, without text to video: about 25 GB"
            onActivated: act.run(["video-install", "i2v-only"], () => { page.say("Getting Wan 2.2 (picture to video)…"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.video && page.pic.video.installed
            icon: "film"; chevron: false; interactive: false
            title: "Video: Wan 2.2 14B (" + (page.pic && page.pic.video ? page.pic.video.quant : "") + ")"
            sub: (page.pic && page.pic.video && page.pic.video.i2vOnly ? "Picture to video" : "Text to video and picture to video")
                 + ". In ComfyUI: Workflow › Browse Templates › Video › Wan 2.2 14B, with the Unet Loader (GGUF) for the two models. Other LoRAs can be added by hand in ~/ComfyUI/models/loras"
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.video && page.pic.video.installed && !page.pic.video.installing
            icon: "trash"; title: "Remove video (Wan 2.2)"
            sub: "Only what Hearth downloaded for it goes (and the GGUF loader, if Hearth got it). Your own models, LoRAs and pictures stay"
            onActivated: act.run(["video-remove"], () => { page.say("Wan 2.2 removed"); page.refresh(); }, e => page.say(e, true))
        }
        // LTX-2.5, beside Wan 2.2 (the owner, Dec 25, 2026): video with its sound.
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.ltx && page.pic.ltx.installing
            icon: "film"; chevron: false; interactive: false
            title: "Getting LTX-2.5 video… " + (page.pic && page.pic.ltx ? page.pic.ltx.progress || 0 : 0) + "%"
            sub: page.pic && page.pic.ltx ? (page.pic.ltx.step || "starting") + ". It carries on where it stopped if it's interrupted" : ""
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.ltx && !page.pic.ltx.installing && !page.pic.ltx.installed && !page.pic.ltx.cant
            icon: "film"; badge: "New"
            title: "Add video with sound (LTX-2.5)"
            sub: (page.pic && page.pic.ltx && page.pic.ltx.error ? "Didn't finish: " + page.pic.ltx.error + ". " : "")
                 + "Text to video and picture to video in ComfyUI, with speech and sound. About 37 GB, each file checked before it's used. It's bigger than a 12 GB card, so it also uses about 20 GB of the PC's memory while it works. Nothing starts by itself"
            onActivated: act.run(["ltx-install"], () => { page.say("Getting LTX-2.5… it's a big download"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.ltx && !page.pic.ltx.installing && !page.pic.ltx.installed && !page.pic.ltx.cant
            icon: "open"; title: "LTX-2.5's terms"
            sub: "Its makers ask you to accept these on Hugging Face before it downloads from them. Free unless a company makes $10 million a year or more. A copy in your own bucket needs nothing"
            onActivated: page.openUrl(page.pic.ltx.page)
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.ltx && !page.pic.ltx.installing && !page.pic.ltx.installed && !!page.pic.ltx.cant
            icon: "film"; chevron: false; interactive: false; opacity: 0.55
            title: "Video with sound (LTX-2.5) won't run here"
            sub: page.pic && page.pic.ltx ? page.pic.ltx.cant : ""
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.ltx && page.pic.ltx.installed && !page.pic.ltx.installing
            icon: "film"; chevron: false; interactive: false
            title: "Video with sound: LTX-2.5"
            sub: "Text to video and picture to video. In ComfyUI: Workflow › Browse Templates › Video › LTX-2.5, and pick the file ending in nvfp4 in Load Diffusion Model. Short clips at 960 × 512 first: longer and bigger ones take much longer"
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !!page.pic.ltx && page.pic.ltx.installed && !page.pic.ltx.installing
            icon: "trash"; title: "Remove video with sound (LTX-2.5)"
            sub: "Only what Hearth downloaded for it goes. Wan 2.2, your own models and your videos stay"
            onActivated: act.run(["ltx-remove"], () => { page.say("LTX-2.5 removed"); page.refresh(); }, e => page.say(e, true))
        }
        SetSwitch {
            visible: !!page.pic && page.pic.installed
            icon: "pad"; title: "Stop it while I play"
            sub: "ComfyUI holds graphics memory: with Light mode on it stops when Game Mode or a game starts and starts again after. Off: it keeps the memory while you play"
            checked: !!page.pic && page.pic.pause
            onToggled: v => page.set("picturesPause", v ? "on" : "off")
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !page.pic.installing
            icon: "update"; title: "Update ComfyUI"
            sub: "To " + (page.pic ? page.pic.tag : "") + " (the release this Hearth version checks) and its requirements. Files you changed in ComfyUI stop it instead of being written over"
                 + (page.pic && page.pic.torch ? " · PyTorch " + page.pic.torch + (page.pic.gpu ? " on " + page.pic.gpu : " (it didn't see the graphics card)") : "")
            onActivated: act.run(["pictures-update"], () => { page.say("Updating ComfyUI…"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.pic && page.pic.takenOver
            icon: "back"; title: "Give your own ComfyUI service back"
            sub: "Hearth's turns off and your comfyui.service comes back on, the way it was before"
            onActivated: act.run(["pictures-giveback"], () => { page.say("Your own ComfyUI service is back"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !page.pic.on && !page.picOwnerRuns
            icon: "trash"; title: "Remove ComfyUI"
            sub: "ComfyUI and its Python environment go. Your models, pictures (output) and workflows stay in ~/ComfyUI"
            onActivated: act.run(["pictures-remove"], () => { page.say("ComfyUI removed. Your models and pictures stay"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.pic && page.pic.installed && !page.pic.on && !page.picOwnerRuns
            icon: "trash"
            title: page.modelsRm === 0 ? "Remove ComfyUI and its models" : page.modelsRm === 1 ? "Sure? Your models will be deleted" : "Really delete " + (page.pic ? page.pic.modelFiles.length : 0) + " models? This can't be undone"
            sub: page.modelsRm === 0 ? "Also deletes ~/ComfyUI/models (asks twice). Your pictures and workflows still stay"
                 : page.modelsRm === 1 ? "Select again to go on, or leave this page to keep them" : "Select once more to delete them now"
            onActivated: {
                if (page.modelsRm < 2) { page.modelsRm += 1; return; }
                page.modelsRm = 0;
                act.run(["pictures-remove", "models", "sure", "really-sure"], () => { page.say("ComfyUI and its models removed"); page.refresh(); }, e => page.say(e, true));
            }
        }
    }

    // ---- Voice Studio: Hearth's own voice studio (hearth-voice-studio), on the graphics card
    SetRow {
        boxed: true
        visible: !!page.vs && page.vs.installing
        icon: "vol"; chevron: false; interactive: false
        title: "Installing Voice Studio… " + (page.vs ? page.vs.progress || 0 : 0) + "%"
        sub: page.vs ? (page.vs.step || "starting") + ". It keeps going if you leave this page" : ""
    }
    SetRow {
        boxed: true
        badge: "New"
        visible: !!page.vs && !page.vs.installed && !page.vs.installing
        icon: "vol"; title: "Install Voice Studio"
        sub: (page.vs && page.vs.error ? "Didn't install: " + page.vs.error + ". Try again. " : "")
             + "Your own voice studio: speak in any voice, clone a voice from a short recording, design one from words, transcribe, narrate audiobooks and dub videos, for your devices and the Command Center. "
             + "About 14 GB in your Home (PyTorch, OmniVoice, Whisper, Demucs). OmniVoice's voice model is free for personal, non-commercial use (CC BY-NC); everything else is open source (Apache, MIT)"
        value: "Install"
        onActivated: act.run(["studio-install"], () => { page.say("Installing Voice Studio… it keeps going in the background"); page.refresh(); }, e => page.say(e, true))
    }
    SetSwitch {
        boxed: true
        visible: !!page.vs && page.vs.installed
        icon: "vol"; title: "Voice Studio"
        sub: !page.vs ? "" : !page.vs.on ? "Off · speak, clone, design, transcribe, audiobooks, dubbing" + (page.vs.voices ? " · " + page.vs.voices + (page.vs.voices === 1 ? " voice" : " voices") : "")
             : page.vs.paused ? "Stopped while you play (Light mode); its queue carries on after"
             : page.vs.active ? (page.vs.healthy ? "Running" + (page.vs.queue ? " · " + page.vs.queue + " in the queue" : "") : "Starting…")
             : "Starting…"
        chip: page.vs && page.vs.on ? (page.vs.paused ? "Paused" : page.vs.active && page.vs.healthy ? "Running" : "Starting") : "Off"
        chipKind: page.vs && page.vs.on && page.vs.active && page.vs.healthy ? "ok" : "off"
        value: page.vs && page.vs.on ? "Your devices only" : ""
        checked: !!page.vs && page.vs.on
        onToggled: v => page.set("studioOn", v ? "on" : "off", v ? (page.vs && (page.vs.pin || page.vs.serverPin) ? "Voice Studio on: only your devices (the Hearth network), and this PC" : "Voice Studio on. Set its PIN below so you can open it") : "Voice Studio off")
    }
    SetRow {
        boxed: true
        visible: !!page.vs && page.vs.installed && page.vs.on
        icon: "open"; title: "Open Voice Studio"
        sub: (page.vs ? (page.vs.url || page.vs.local) : "") + (page.vs && !page.vs.pin && !page.vs.serverPin ? " · set a PIN first (below)" : " · on your laptop too, over the Hearth network")
        onActivated: page.openUrl(page.vs.local)
    }
    SetExpander {
        visible: !!page.vs && page.vs.installed
        icon: "gear"; title: "Voice Studio: PIN, apps, while you play"; sub: "The PIN for its page, the address and key for the Command Center, removing it"
        anchor: "studio"
        SetRow {
            id: vsPinRow
            icon: "lock"; title: "PIN for Voice Studio"
            sub: page.vs && page.vs.pin ? "Its own PIN is set. A new one signs every device out; only its hash is kept"
                 : page.vs && page.vs.serverPin ? "Uses your Server mode PIN. Set one here to give Voice Studio its own"
                 : "4 to 12 digits. Nobody can open the page until you set one"
            value: page.vs && page.vs.pin ? "●●●●●● · Change" : "Set"
            onActivated: { page.vsPinOpen = !page.vsPinOpen; if (page.vsPinOpen) { vsPad.clear(); Qt.callLater(vsPad.focusPad); } }
        }
        SetPinPad {
            id: vsPad
            visible: page.vsPinOpen
            Layout.leftMargin: 56; Layout.rightMargin: 18; Layout.topMargin: 6; Layout.bottomMargin: 6
            minLength: 4; maxLength: 12
            hint: "Type a PIN of 4 to 12 digits for Voice Studio's page"
            onSubmitted: pin => {
                if (!/^[0-9]{4,12}$/.test(pin)) { page.say("Use 4 to 12 digits (numbers only)", true); return; }
                act.run(["studio-pin"], () => { vsPad.clear(); page.vsPinOpen = false; vsPinRow.forceActiveFocus(); page.say("PIN set ✓"); page.refresh(); },
                        e => { vsPad.clear(); page.say(e, true); }, pin);
            }
        }
        SetRow {
            visible: !!page.vs && page.vs.pin
            icon: "back"; title: page.vs && page.vs.serverPin ? "Use Server mode's PIN instead" : "Clear Voice Studio's PIN"
            sub: page.vs && page.vs.serverPin ? "Its own PIN goes; Server mode's PIN opens it" : "Nobody can open the page until a PIN is set again"
            onActivated: act.run(["studio-pin-clear"], () => { page.say("Done"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            icon: "clipboard"; title: "Address for the Command Center"
            sub: (page.vs ? (page.vs.url || page.vs.local) : "") + " · in Settings › Voice › Add a speech server › OpenAI-compatible speech API" + (page.vs && !page.vs.url ? " (turn on the Hearth network for the address your other devices use)" : "")
            value: "Copy"
            onActivated: { Quickshell.execDetached(["wl-copy", page.vs.url || page.vs.local]); page.say("Copied ✓ Now copy the key below"); }
        }
        SetRow {
            icon: "lock"; title: "API key for apps"
            sub: "The Command Center and other apps send it with each request. Copy it into the speech server's key field"
            value: "Copy"
            onActivated: act.run(["studio-key"], r => { Quickshell.execDetached(["wl-copy", r.key]); page.say("Key copied ✓"); }, e => page.say(e, true))
        }
        SetRow {
            icon: "restart"; title: "Make a new key"
            sub: "The old key stops working: apps using it need the new one"
            onActivated: act.run(["studio-key-new"], r => { Quickshell.execDetached(["wl-copy", r.key]); page.say("New key copied ✓"); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.vs && page.vs.on
            icon: "lock"; chevron: false; interactive: false; title: "Who can reach it"
            sub: "Your devices (the Hearth network), and this PC: it listens only on this PC" + (page.vs && page.vs.listen.length > 1 ? " and " + page.vs.listen[1] : " and its Hearth network address") + ", Hearth's firewall rule lets only your devices reach port 8890, and the page asks for the PIN"
        }
        SetSwitch {
            icon: "pad"; title: "Stop it while I play"
            sub: "Voice Studio uses the graphics card. On: it stops when Game Mode or a game starts (with Light mode on); audiobooks and dubs waiting in its queue carry on after"
            checked: !!page.vs && page.vs.pause
            onToggled: v => page.set("studioPause", v ? "on" : "off")
        }
        SetRow {
            visible: !!page.vs && page.vs.installed && !page.vs.on
            icon: "trash"; title: "Remove Voice Studio"
            sub: "Its engines and downloaded models go (about 14 GB). Your voices, audiobooks, dubs and transcripts stay"
            onActivated: act.run(["studio-remove"], () => { page.say("Voice Studio removed. Your voices and work are kept"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.vs && page.vs.installed && !page.vs.on
            icon: "trash"
            title: page.studioRm === 0 ? "Remove Voice Studio and your voices" : page.studioRm === 1 ? "Sure? Your voices and finished work will be deleted" : "Really delete " + (page.vs ? page.vs.voices : 0) + " voices and your work? This can't be undone"
            sub: page.studioRm === 0 ? "Also deletes your cloned and designed voices, audiobooks, dubs and transcripts (asks twice)" : "Select again to go on, or leave this page to keep them"
            onActivated: {
                if (page.studioRm < 2) { page.studioRm += 1; return; }
                page.studioRm = 0;
                act.run(["studio-remove", "voices", "sure", "really-sure"], () => { page.say("Voice Studio and your voices removed"); page.refresh(); }, e => page.say(e, true));
            }
        }
    }

    // ---- AI voices (Kokoro): the fast voice on the CPU, kept for everyone who uses it
    SetRow {
        boxed: true
        visible: !!page.voi && page.voi.installing
        icon: "wave"; chevron: false; interactive: false
        title: "Installing Kokoro… " + (page.voi ? page.voi.progress || 0 : 0) + "%"
        sub: page.voi ? (page.voi.step || "starting") : ""
    }
    SetRow {
        boxed: true
        visible: !!page.voi && !!page.voi.owner && page.voi.owner.active && !page.voi.takenOver
        icon: "wave"; title: "Take over your own Kokoro"
        sub: "Your \"kokoro\" container is running, and it answers your home network too. Take it over: it's stopped (never deleted; Give it back starts it again) and Hearth runs its own copy, your devices only"
        value: "Take over"
        onActivated: act.run(["voices-takeover"], r => { page.say(r.note || "Hearth runs Kokoro now"); page.refresh(); }, e => page.say(e, true))
    }
    SetRow {
        boxed: true
        badge: "New"
        visible: !!page.voi && !page.voi.installed && !page.voi.installing
        icon: "wave"; title: "Install AI voices (Kokoro)"
        interactive: !!page.voi && page.voi.pinned && page.voi.podman
        sub: (page.voi && page.voi.error ? "Didn't install: " + page.voi.error + ". Try again. " : "")
             + (page.voi && !page.voi.pinned ? "Comes with the next Hearth OS update"
                : "Natural voices for the Hearth AI Command Center. Kokoro-FastAPI " + (page.voi ? page.voi.tag : "") + " for the CPU (no graphics card needed), in Podman, by the exact image Hearth pins (Podman checks it): a few GB")
        onActivated: if (page.voi && page.voi.pinned && page.voi.podman) act.run(["voices-install"], () => { page.say("Downloading Kokoro…"); page.refresh(); }, e => page.say(e, true))
    }
    SetSwitch {
        boxed: true
        visible: !!page.voi && page.voi.installed
        icon: "wave"; title: "AI voices"
        sub: !page.voi ? "" : !page.voi.on ? "Off · Kokoro-FastAPI " + (page.voi.version || page.voi.tag) + " is installed"
             : page.voi.paused ? "Stopped while you play (Light mode); it starts again after"
             : page.voi.failing ? "On, but failing to start: " + (page.voi.failReason || "it stopped")
             : page.voi.active ? (page.voi.healthy ? "Running · " + (page.voi.voices ? page.voi.voices + " voices" : "ready") : "Starting… (loading the voice model)")
             : "Starting…"
        chip: page.voi && page.voi.on ? (page.voi.paused ? "Paused" : page.voi.failing ? "Not running" : page.voi.active && page.voi.healthy ? "Running" : "Starting") : "Off"
        chipKind: page.voi && page.voi.on && page.voi.active && page.voi.healthy ? "ok" : page.voi && page.voi.on && page.voi.failing ? "warn" : "off"
        value: page.voi && page.voi.on ? "Your devices only" : ""
        checked: !!page.voi && page.voi.on
        onToggled: v => page.set("voicesOn", v ? "on" : "off", v ? "AI voices on: only your devices (the Hearth network), and this PC" : "AI voices off")
    }
    SetRow {
        boxed: true
        visible: !!page.voi && page.voi.installed && page.voi.on && !!page.voi.failing
        icon: "warn"; title: "AI voices are on, but failing to start"
        sub: page.cap(page.voi ? page.voi.failReason : "") + ". Try again starts them once more; Show log says what they printed"
        value: "Try again"
        onActivated: page.fixSvc("kokoro", "AI voices")
    }
    SetRow {
        boxed: true
        visible: !!page.voi && page.voi.installed && page.voi.on && !!page.voi.failing
        icon: "file"; title: "Show log"
        sub: page.svcLog.kokoro || "The last lines they printed"
        value: "Show"
        onActivated: page.showLog("kokoro")
    }
    SetExpander {
        visible: !!page.voi && page.voi.installed
        icon: "gear"; title: "AI voices: address, while you play"; sub: "The address for the Command Center, who can reach it, removing it"
        anchor: "voices"
        SetRow {
            visible: !!page.voi && page.voi.installed
            icon: "clipboard"; title: "Paste this into the Command Center"
            sub: page.voi && page.voi.url ? page.voi.url + " · in Settings › Voice › Speech servers › Kokoro-FastAPI"
                 : "Turn on the Hearth network (Settings › Hearth network) to get the address for your other devices. On this PC: " + (page.voi ? page.voi.local : "")
            value: page.voi && page.voi.url ? "Copy" : ""
            onActivated: if (page.voi && page.voi.url) { Quickshell.execDetached(["wl-copy", page.voi.url]); page.say("Copied ✓"); }
        }
        SetRow {
            visible: !!page.voi && page.voi.installed && page.voi.on
            icon: "lock"; chevron: false; interactive: false; title: "Who can reach it"
            sub: "Your devices (the Hearth network), and this PC: it listens only on this PC" + (page.voi && page.voi.listen.length > 1 ? " and " + page.voi.listen[1] : page.voi && page.voi.listen.length === 1 ? " (the Hearth network wasn't up when it started: turn it off and on again once it is)" : " and its Hearth network address") + ", and Hearth's firewall rule lets only your devices reach port 8880"
        }
        SetSwitch {
            visible: !!page.voi && page.voi.installed
            icon: "pad"; title: "Stop it while I play"
            sub: "Kokoro runs on the CPU and leaves the graphics card alone, so it can keep talking while you play. On: it stops when Game Mode or a game starts (with Light mode on)"
            checked: !!page.voi && page.voi.pause
            onToggled: v => page.set("voicesPause", v ? "on" : "off")
        }
        SetRow {
            visible: !!page.voi && page.voi.takenOver
            icon: "back"; title: "Give your own Kokoro back"
            sub: "Hearth's turns off and your \"kokoro\" container starts again if it was running"
            onActivated: act.run(["voices-giveback"], () => { page.say("Your own Kokoro is back"); page.refresh(); }, e => page.say(e, true))
        }
        SetRow {
            visible: !!page.voi && page.voi.installed && !page.voi.on
            icon: "trash"; title: "Remove Kokoro"
            sub: "Hearth's copy and its image go. Your own \"kokoro\" container, if you have one, is never touched"
            onActivated: act.run(["voices-remove"], r => { page.say(r.note || "Kokoro removed"); page.refresh(); }, e => page.say(e, true))
        }
    }

    // AI chat (the AI service for the Hearth AI Command Center): its own page, Home server › Services › AI chat.
    SetRow { boxed: true; chevron: true;
        visible: page.aiShown || (!!page.cfg && page.cfg.showHidden)
        icon: "chat"; title: "AI chat"
        sub: (page.ai ? page.appLine(page.ai, "Ollama") : "") + ". For the Hearth AI Command Center: chat models on the graphics card, reachable only by your devices (the Hearth network) or on this PC"
        chip: page.ai && page.ai.on ? (page.ai.active ? "Running" : page.ai.paused ? "Paused" : page.ai.failing ? "Not running" : "Starting") : ""
        chipKind: page.ai && page.ai.on && !page.ai.active && page.ai.failing ? "warn" : "ok"
        onActivated: SettingsNav.openPage("hs-ai")
    }
    SetRow {
        boxed: true
        visible: (page.aiShown || (!!page.cfg && page.cfg.showHidden)) && !!page.ai && page.ai.on && !!page.ai.failing
        icon: "warn"; title: "The AI service is on, but failing to start"
        sub: page.cap(page.ai ? page.ai.failReason : "") + ". Try again loads its settings again and starts it; Show log says what it printed"
        value: "Try again"
        onActivated: page.fixSvc("ollama", "The AI service")
    }
    SetRow {
        boxed: true
        visible: (page.aiShown || (!!page.cfg && page.cfg.showHidden)) && !!page.ai && page.ai.on && !!page.ai.failing
        icon: "file"; title: "Show log"
        sub: page.svcLog.ollama || "The last lines it printed"
        value: "Show"
        onActivated: page.showLog("ollama")
    }
    SetRow {
        boxed: true
        visible: (page.aiShown || (!!page.cfg && page.cfg.showHidden)) && !!page.ai && page.ai.on && !!page.ai.hearthUrl
        icon: "link"; title: "The AI service (Ollama) on Hearth Link"
        sub: (page.ai ? page.ai.hearthUrl : "") + " · from your paired devices, at home or away"
        value: "Copy"
        onActivated: page.copyUrl(page.ai.hearthUrl)
    }
    SetRow {
        boxed: true
        visible: (page.aiShown || (!!page.cfg && page.cfg.showHidden)) && !!page.ai && page.ai.on && !!page.ai.hearthUrl
        icon: "open"; title: "Open"
        sub: page.ai ? page.ai.hearthUrl : ""
        onActivated: page.openUrl(page.ai.hearthUrl)
    }

    // ---------------------------------------------------------------- the others, which have their own pages
    SetHeader { text: "Also on this PC" }
    SetRow { boxed: true; chevron: true;
        icon: "play"; title: "Remote play"
        sub: "Sunshine: play this PC's games on your laptop, phone or TV with Moonlight, at home or through Tailscale; Use this PC from anywhere is there too"
        chip: page.sv && page.sv.remote ? "Running" : ""
        onActivated: SettingsNav.openPage("remote")
    }
    SetRow { boxed: true; chevron: true;
        icon: "sync"; title: "Folder sync"
        sub: "Syncthing: keep a folder the same on your Hearth devices, like a private Dropbox"
        value: page.sv && page.sv.syncs ? page.sv.syncs + (page.sv.syncs === 1 ? " folder" : " folders") : ""
        onActivated: SettingsNav.openPage("hs-backups")
    }
    SetRow { boxed: true; chevron: true;
        icon: "archive"; title: "Game archive"
        sub: "Hearth Storage: move games here to free space on your Hearth devices, and bring them back any time"
        value: page.sv && page.sv.storage ? "On" : ""
        onActivated: SettingsNav.openPage("link")
    }

    Text {
        visible: !!page.st && !!page.st.applied && page.st.applied.ok === false
        Layout.fillWidth: true
        text: page.st && page.st.applied ? "Saved, but the system couldn't be changed to match: " + (page.st.applied.error || "") : ""
        color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    Text {
        visible: !!page.st && !!page.st.applied && !!page.st.applied.ok && !!page.st.applied.result && !!page.st.applied.result.apps && !!page.st.applied.result.apps.mediaNote
        Layout.fillWidth: true
        text: page.st && page.st.applied && page.st.applied.result && page.st.applied.result.apps ? (page.st.applied.result.apps.mediaNote || "") : ""
        color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    Text {
        visible: page.msg !== ""
        Layout.fillWidth: true
        text: page.msg; color: page.bad ? Theme.danger : Theme.flame; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
}
