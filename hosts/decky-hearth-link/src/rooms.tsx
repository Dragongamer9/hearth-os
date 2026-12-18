// Rooms in Game Mode (Mantel with rooms, board 8: docs/mockups/rooms/rooms-8-handheld.png; checklist
// docs/mockups/checklists/rooms-more.md). Steam's own pages stay Valve's; this is what Hearth draws in Quick Access:
// the room you're in, the rooms row (walk into one: main.py rooms_walk, the same rooms Mantel keeps), four tiles
// (Remote Play, Saves, Helper, Desktop), volume and brightness, and the room's fan and power. Everything takes the
// room's colour and is reachable with the controller (◀ ▶ along the rooms, A to pick, B closes Quick Access).
// Every state shown is read live (red flag 18); a tile that can't do anything right now says why (red flag 17).
import { DialogButton, Focusable, PanelSection, PanelSectionRow, SliderField } from "@decky/ui";
import { callable } from "@decky/api";
import { useEffect, useRef, useState } from "react";
import { Answer } from "./model";
import { getStatus, linkCall } from "./link";

export interface Room { id: string; name: string; icon: string; color: string; line: string; power: string }
export interface RoomsState {
  current: string; rooms: Room[]; error?: string;
  power: { supported: boolean; mode: string; watts: number | null; error: string };
  volume: number | null; brightness: number | null;
  fixer: { running: boolean; path: string }; remotePlay: string; desktop: boolean;
}
const getRooms = callable<[], RoomsState>("rooms");
const walkRoom = callable<[id: string], { ok: boolean; error?: string; note?: string }>("rooms_walk");
const roomPower = callable<[], { ok: boolean; error?: string; mode?: string }>("rooms_power");
const setLevel = callable<[kind: string, value: number], boolean>("rooms_level");
const toDesktop = callable<[], boolean>("rooms_desktop");

// Hearth's own accent when a room has no colour of its own (Desk, until you pick one), as Mantel does.
export const OWN = "#ff8a3d";
const ICON: Record<string, string> = { display: "🖥", couch: "🛋", car: "🚗", pad: "🎮", moon: "🌙", tv: "📺", home: "🏠", doc: "📄", film: "🎬",
  palette: "🎨", globe: "🌐", chat: "💬", rocket: "🚀", leaf: "🍃", steam: "♨", desktops: "▦" };
export const POWER_WORDS: Record<string, string> = { "power-saver": "Quiet", balanced: "Balanced", performance: "Performance" };
export const colorOf = (r: Room | undefined) => (r && /^#[0-9a-f]{6}$/i.test(r.color) ? r.color : OWN);
/** Words on a colour: dark on light colours, white on dark ones. */
export function inkOn(hex: string): string {
  const n = parseInt(hex.slice(1), 16), r = (n >> 16) / 255, g = ((n >> 8) & 255) / 255, b = (n & 255) / 255;
  return r * 0.2126 + g * 0.7152 + b * 0.0722 > 0.45 ? "#1b1006" : "#ffffff";
}
export const alpha = (hex: string, a: number) => hex + Math.round(a * 255).toString(16).padStart(2, "0");
/** The fan and power line: "Quiet · 15 W". */
export function powerLine(st: RoomsState, room: Room | undefined): string {
  const mode = (room && room.power) || st.power.mode;
  return `${POWER_WORDS[mode] || "Balanced"}${st.power.watts ? ` · ${Math.round(st.power.watts)} W` : ""}`;
}
/** The Remote Play tile: one of your devices that's on, from Hearth Link. */
export function remoteTile(s: Answer | null): { on: boolean; line: string } {
  if (!s || !s.running) return { on: false, line: "Hearth Link isn't running" };
  const pc = s.peers.find((p) => p.online);
  return pc ? { on: true, line: `${pc.name} is on` } : { on: false, line: "None of your devices is on" };
}

declare const SteamClient: any;
declare const appStore: any;
/** Opens a Hearth app in Game Mode the way Steam opens anything: as a non-Steam shortcut (added once, then reused). */
async function openInSteam(name: string, exe: string): Promise<string> {
  try {
    const a = SteamClient && SteamClient.Apps;
    if (!a || typeof a.AddShortcut !== "function" || typeof a.RunGame !== "function") return "Steam can't open it from here: open it from your library";
    const key = "hearth-rooms-app:" + exe;
    let id = Number(localStorage.getItem(key) || 0);
    const have = () => (typeof appStore !== "undefined" && appStore && typeof appStore.GetAppOverviewByAppID === "function" ? appStore.GetAppOverviewByAppID(id) : null);
    if (!id || !have()) {
      id = await a.AddShortcut(name, exe, "", "");
      if (!id || typeof id !== "number") return "Steam didn't add it";
      if (typeof a.SetShortcutName === "function") a.SetShortcutName(id, name);
      localStorage.setItem(key, String(id));
      await new Promise((r) => setTimeout(r, 500));
    }
    const ov = have();
    const gid = ov && ov.m_gameid ? String(ov.m_gameid) : ((BigInt(id) << BigInt(32)) | BigInt(0x02000000)).toString();
    a.RunGame(gid, "", -1, 100);
    return "";
  } catch (e) {
    return `Couldn't open it: ${String(e).slice(0, 120)}`;
  }
}

const CSS = `
.hearth-rooms .hr-chip, .hearth-rooms .hr-tile, .hearth-rooms .hr-row { min-width: 0; transition: background-color .2s cubic-bezier(.33,1,.68,1); }
.hearth-rooms .gpfocus, .hearth-rooms .hr-chip:focus-visible, .hearth-rooms .hr-tile:focus-visible, .hearth-rooms .hr-row:focus-visible { outline: 3px solid #ffffff; outline-offset: 1px; }
@media (prefers-reduced-motion: reduce) { .hearth-rooms * { transition: none !important; } }`;

export function RoomsSection() {
  const [st, setSt] = useState<RoomsState | null>(null);
  const [link, setLink] = useState<Answer | null>(null);
  const [msg, setMsg] = useState<{ t: string; bad?: boolean } | null>(null);
  const [sure, setSure] = useState(false);
  const alive = useRef(true);
  const again = () => {
    getRooms().then((v) => alive.current && setSt(v)).catch(() => alive.current && setMsg({ t: "Couldn't read your rooms", bad: true }));
    getStatus().then((v) => alive.current && setLink(v)).catch(() => {});
  };
  useEffect(() => {
    again();
    const t = setInterval(again, 5000);
    return () => { alive.current = false; clearInterval(t); };
  }, []);
  if (!st) return null;
  const here = st.rooms.find((r) => r.id === st.current) || st.rooms[0];
  const c = colorOf(here);
  const walk = async (r: Room) => {
    if (r.id === st.current) return;
    setMsg(null);
    const v: { ok: boolean; error?: string; note?: string } = await walkRoom(r.id).catch(() => ({ ok: false, error: "That didn't work" }));
    if (!v.ok) setMsg({ t: v.error || "That didn't work", bad: true });
    else setMsg(v.note ? { t: v.note } : { t: `You're in ${r.name}` });
    again();
  };
  const power = async () => {
    const v: { ok: boolean; error?: string; mode?: string } = await roomPower().catch(() => ({ ok: false, error: "That didn't work" }));
    setMsg(v.ok ? { t: `${here.name}: ${POWER_WORDS[v.mode || ""] || "Balanced"}` } : { t: v.error || "That didn't work", bad: true });
    again();
  };
  const open = async (name: string, path: string) => { const e = await openInSteam(name, path); if (e) setMsg({ t: e, bad: true }); };
  const remote = remoteTile(link);
  const linkUp = !!link && link.running === true;
  const saves = linkUp && (link as any).storage ? (link as any).storage.savesFollow === true : false;
  const tiles: { id: string; icon: string; title: string; line: string; on: boolean; can: string; run: () => void }[] = [
    { id: "remote", icon: "📡", title: "Remote Play", line: remote.line, on: remote.on, can: st.remotePlay ? "" : "PC Remote Play isn't installed (Hearth Store)",
      run: () => open("Hearth PC Remote Play", st.remotePlay) },
    { id: "saves", icon: "☁", title: "Saves", line: !linkUp ? "Hearth Link isn't running" : saves ? "Follow you" : "Stay on this device", on: saves, can: linkUp ? "" : "Hearth Link isn't running",
      run: async () => { const r = await linkCall("storage.saves.set", { follow: !saves }).catch(() => ({ ok: false, error: "That didn't work" } as any)); if (!r.ok) setMsg({ t: r.error || "That didn't work", bad: true }); again(); } },
    { id: "helper", icon: "🔥", title: "Helper", line: st.fixer.running ? "Hearth Game Fixer is open" : "Fix this game", on: st.fixer.running,
      can: st.fixer.path ? "" : "Hearth Game Fixer isn't installed (Hearth Store)", run: () => open("Hearth Game Fixer", st.fixer.path) },
    { id: "desktop", icon: "🖥", title: "Desktop", line: sure ? "Press again: Steam closes first" : "Go to Mantel", on: st.desktop, can: "",
      run: async () => { if (!sure) { setSure(true); setTimeout(() => alive.current && setSure(false), 6000); return; } setSure(false); if (!(await toDesktop().catch(() => false))) setMsg({ t: "Couldn't switch from here: use Steam's Power › Switch to Desktop", bad: true }); } },
  ];
  const tileStyle = (on: boolean): any => ({ display: "flex", flexDirection: "column", alignItems: "flex-start", gap: 2, padding: "10px 12px", borderRadius: 12, textAlign: "left",
    background: on ? alpha(c, 0.28) : "rgba(255,255,255,0.05)", border: `2px solid ${on ? c : "rgba(255,255,255,0.10)"}`, color: "#f2f4f7", minHeight: 74 });
  return (
    <PanelSection>
      <style>{CSS}</style>
      <div className="hearth-rooms" style={{ display: "flex", flexDirection: "column", gap: 10, padding: "4px 2px 6px" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span style={{ fontSize: 22 }}>🔥</span>
          <span style={{ fontSize: 20, fontWeight: 700, flex: 1 }}>Hearth</span>
          <span style={{ background: c, color: inkOn(c), borderRadius: 16, padding: "4px 12px", fontWeight: 700, fontSize: 14 }}>{ICON[here.icon] || "▦"} {here.name}</span>
        </div>
        {st.error && <div style={{ fontSize: 12, color: "#ffb37a" }}>{st.error}</div>}
        <div style={{ fontSize: 11, fontWeight: 700, letterSpacing: ".1em", color: "#8d99a8" }}>ROOMS</div>
        <Focusable style={{ display: "flex", flexWrap: "wrap", gap: 6 }} {...({ "flow-children": "horizontal" } as any)}>
          {st.rooms.map((r) => {
            const rc = colorOf(r), now = r.id === st.current;
            return (
              <DialogButton key={r.id} className="hr-chip" onClick={() => walk(r)} {...({ "aria-label": now ? `${r.name}, you are here` : `Walk into ${r.name}` } as any)}
                style={{ width: "auto", minWidth: 0, padding: "6px 12px", borderRadius: 18, fontWeight: 700, fontSize: 14,
                  background: now ? rc : alpha(rc, 0.08), color: now ? inkOn(rc) : "#f2f4f7", border: `2px solid ${now ? "#ffffff" : alpha(rc, 0.8)}` }}>
                {ICON[r.icon] || "▦"} {r.name}
              </DialogButton>
            );
          })}
        </Focusable>
        <Focusable style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }} {...({ "flow-children": "grid" } as any)}>
          {tiles.map((t) => (
            <DialogButton key={t.id} className="hr-tile" disabled={!!t.can} onClick={t.run} {...({ "aria-label": `${t.title}: ${t.on ? "On" : "Off"}. ${t.can || t.line}` } as any)}
              style={{ ...tileStyle(t.on), opacity: t.can ? 0.55 : 1 }}>
              <span style={{ display: "flex", width: "100%", justifyContent: "space-between", fontSize: 18 }}>
                <span>{t.icon}</span><span style={{ fontSize: 12, fontWeight: 700, color: t.on ? "#ffffff" : "#8d99a8" }}>{t.on ? "On" : "Off"}</span>
              </span>
              <span style={{ fontSize: 15, fontWeight: 700 }}>{t.title}</span>
              <span style={{ fontSize: 12, color: "#c3cad4" }}>{t.can || t.line}</span>
            </DialogButton>
          ))}
        </Focusable>
      </div>
      {st.volume !== null && (
        <PanelSectionRow>
          <SliderField label="🔊 Volume" value={st.volume} min={0} max={100} step={5} showValue
            onChange={(v: number) => { setSt({ ...st, volume: v }); setLevel("volume", v); }} />
        </PanelSectionRow>
      )}
      {st.brightness !== null && (
        <PanelSectionRow>
          <SliderField label="☀ Brightness" value={st.brightness} min={5} max={100} step={5} showValue
            onChange={(v: number) => { setSt({ ...st, brightness: v }); setLevel("brightness", v); }} />
        </PanelSectionRow>
      )}
      <PanelSectionRow>
        <DialogButton className="hr-row" disabled={!st.power.supported} onClick={power}
          style={{ display: "flex", alignItems: "center", gap: 10, width: "100%", boxSizing: "border-box", padding: "10px 12px", borderRadius: 12, textAlign: "left", background: "rgba(255,255,255,0.05)",
            border: "2px solid rgba(255,255,255,0.10)", color: "#f2f4f7", opacity: st.power.supported ? 1 : 0.55 }}>
          <span style={{ fontSize: 18 }}>🌡</span>
          <span style={{ display: "flex", flexDirection: "column", flex: 1 }}>
            <span style={{ fontSize: 15, fontWeight: 700 }}>{st.power.supported ? powerLine(st, here) : "Fan and power"}</span>
            <span style={{ fontSize: 12, color: "#c3cad4" }}>{st.power.supported ? `Fan and power for ${here.name} · press for the next` : st.power.error || "This device has no power modes Hearth can change"}</span>
          </span>
          <span style={{ color: "#8d99a8" }}>›</span>
        </DialogButton>
      </PanelSectionRow>
      {msg && <PanelSectionRow><div style={{ fontSize: 12, color: msg.bad ? "#ffb37a" : "#c3cad4" }}>{msg.t}</div></PanelSectionRow>}
      <div style={{ display: "flex", gap: 14, alignItems: "center", fontSize: 12, color: "#8d99a8", padding: "6px 4px 2px" }}>
        <span>◀ ▶ Rooms</span><span><b style={{ background: "#3fae5a", color: "#fff", borderRadius: 9, padding: "0 6px" }}>A</b> Pick</span>
        <span style={{ marginLeft: "auto" }}><b style={{ background: "#d9483b", color: "#fff", borderRadius: 9, padding: "0 6px" }}>B</b> Close</span>
      </div>
    </PanelSection>
  );
}
