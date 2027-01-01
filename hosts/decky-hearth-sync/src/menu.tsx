// Brackhorn's own page in Steam's side menu (board 99): what's handy while a game is open, all of it reachable with a
// controller. What it shows and does comes from the system (main.py menu_*, hearth-side-menu); a part this PC doesn't
// have isn't there. The older pages (stores, mods, memory) are behind "More". Turned off in Settings, Game Mode, or on a
// system without it, the page is what it was before. Nothing of Steam's own screens is changed.
import { Dropdown, Focusable, SliderField, staticClasses } from "@decky/ui";
import { callable } from "@decky/api";
import { ReactNode, useEffect, useRef, useState } from "react";

interface Device { id: string; name: string; on: boolean; says: string; more: number }
export interface Menu {
  on: boolean; error?: string; battery: number | null; remote: { on: boolean; says: string } | null; saves: { on: boolean } | null;
  over: "off" | "small" | "full" | null; limit: { at: number; top: number } | null; fans: { mode: string } | null; fixer: boolean | null;
  devices: Device[] | null; server: { on: boolean; says: string } | null; sound: { at: number; off: boolean; name: string } | null;
}
const show = callable<[], Menu | null>("menu_show");
const doIt = callable<[what: string, value: string], { error: string } | null>("menu_do");
const gamesOf = callable<[peer: string], { games?: { id: string; title: string }[]; error?: string } | null>("menu_games");
const start = callable<[], unknown>("menu_start");

/** Once Steam is up: what's chosen to be over the game. (Steam writes its own first.) */
export function menuStart() { setTimeout(() => { start().catch(() => {}); }, 20000); }

const C = { accent: "#ff6a13", soft: "#aeaeb2", row: "#2c2c2e", button: "#3f3f44", on: "#5c2a10", text: "#eeeef0" };
const css = `.bh .bh-f{border:2px solid transparent;border-radius:12px;box-sizing:border-box;cursor:pointer}
.bh .bh-f.gpfocus,.bh .bh-f:focus-visible{border-color:${C.accent};background-color:#3a3a3e;outline:none}
.bh .bh-seg{border-radius:0;border-width:2px}.bh .bh-seg:first-child{border-radius:9px 0 0 9px}.bh .bh-seg:last-child{border-radius:0 9px 9px 0}
.bh .bh-seg.picked{background-color:${C.accent};color:#1d0d02}.bh .bh-seg.picked.gpfocus{border-color:#fff}
.bh [style*="--left-track-color"]{--left-track-color:${C.accent} !important}`;

const ICON: Record<string, string> = {
  cast: "M5 12V7h22v17H17M5 17a8 8 0 0 1 8 8M5 21a4 4 0 0 1 4 4M5 25v.1", folder: "M5 8h8l2 3h12v14H5z", pc: "M5 7h22v15H5zM12 27h8M16 22v5",
};
const Icon = ({ name }: { name: string }) => (
  <svg width="20" height="20" viewBox="0 0 32 32" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><path d={ICON[name]} /></svg>
);
/** The Brackhorn: a horned head, front on. One half, then the other. */
export const Mark = ({ size, color = C.accent }: { size: number; color?: string }) => {
  const half = "M78 84C50 88 24 72 18 38 17 28 20 18 26 10 28 36 42 54 66 58 76 60 84 62 90 66zM97 66 72 78 50 96 70 106 78 134 88 164 97 176z";
  return <svg width={size} height={size} viewBox="0 0 200 200" fill={color}><path d={half} /><path d={half} transform="translate(200 0) scale(-1 1)" /></svg>;
};

export const clock = (d: Date) => d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });

export function MenuTitle() {
  return <div className={staticClasses.Title} style={{ display: "flex", alignItems: "center", gap: "10px" }}><Mark size={26} /><span style={{ flex: 1 }}>Brackhorn</span></div>;
}

const Tile = (p: { icon: string; name: string; says: string; on?: boolean; busy?: boolean; act: () => void }) => (
  <Focusable className="bh-f" focusClassName="gpfocus" onActivate={p.act} onClick={p.act}
    style={{ flex: 1, minWidth: 0, padding: "10px", background: p.on ? C.on : C.row, opacity: p.busy ? 0.6 : 1, color: p.on ? "#ffd9c2" : C.soft }}>
    <Icon name={p.icon} />
    <div style={{ color: C.text, fontSize: "13px", fontWeight: 600, marginTop: "4px" }}>{p.name}</div>
    <div style={{ fontSize: "11px", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{p.says}</div>
  </Focusable>
);
const Part = ({ name }: { name: string }) => <div style={{ fontSize: "12px", fontWeight: 600, color: C.soft, padding: "14px 10px 4px" }}>{name}</div>;
const Words = ({ name, sub }: { name: string; sub?: string }) => (
  <div style={{ flex: 1, minWidth: 0 }}>
    <div style={{ fontSize: "14px", fontWeight: 600, color: C.text }}>{name}</div>
    {sub && <div style={{ fontSize: "12px", color: C.soft }}>{sub}</div>}
  </div>
);
const line = { display: "flex", alignItems: "center", gap: "10px", padding: "8px" } as const;
const Row = (p: { name: string; sub?: string; children: ReactNode; stacked?: boolean }) => (
  <div style={{ ...line, flexWrap: p.stacked ? "wrap" : "nowrap" }}><Words name={p.name} sub={p.sub} />{p.children}</div>
);
const Choice = (p: { of: [string, string][]; at: string; pick: (v: string) => void }) => (
  <Focusable flow-children="horizontal" style={{ display: "flex" }}>
    {p.of.map(([v, says]) => (
      <Focusable key={v} className={`bh-f bh-seg${p.at === v ? " picked" : ""}`} focusClassName="gpfocus" onActivate={() => p.pick(v)} onClick={() => p.pick(v)}
        style={{ padding: "5px 11px", fontSize: "12px", fontWeight: 600, backgroundColor: p.at === v ? undefined : C.button }}>{says}</Focusable>
    ))}
  </Focusable>
);
const Switch = (p: { name: string; sub?: string; on: boolean; busy?: boolean; act: (on: boolean) => void }) => (
  <Focusable className="bh-f" focusClassName="gpfocus" role="switch" aria-checked={p.on} style={{ ...line, opacity: p.busy ? 0.6 : 1 }} onActivate={() => !p.busy && p.act(!p.on)} onClick={() => !p.busy && p.act(!p.on)}>
    <Words name={p.name} sub={p.sub} />
    <span style={{ flex: "none", width: "38px", height: "22px", borderRadius: "11px", background: p.on ? C.accent : C.button, position: "relative" }}>
      <i style={{ position: "absolute", top: "3px", left: p.on ? "19px" : "3px", width: "16px", height: "16px", borderRadius: "50%", background: "#fff", transition: "left .15s" }} />
    </span>
  </Focusable>
);
const Press = (p: { name: string; sub?: string; says: string; act: () => void }) => (
  <Focusable className="bh-f" focusClassName="gpfocus" style={line} onActivate={p.act} onClick={p.act}>
    <Words name={p.name} sub={p.sub} /><span style={{ flex: "none", background: C.button, borderRadius: "14px", padding: "5px 13px", fontSize: "12px", fontWeight: 600, color: C.text }}>{p.says}</span>
  </Focusable>
);

/** The music plugin lives in the same page as this one: it says how it's set and hears what's asked. */
export const music = (): { enabled: boolean } | null => (window as any).brackhornMusic ?? null;
const setMusic = (enabled: boolean) => window.dispatchEvent(new CustomEvent("brackhorn-music", { detail: { enabled } }));

export const limits = (at: number, top: number): number[] =>
  [...new Set([0, 30, 40, 60, 90, 120, 144, 165, 240].filter((n) => !top || n <= top).concat(at))].sort((a, b) => a - b);

export function SideMenu({ children }: { children: ReactNode }) {
  const [m, setM] = useState<Menu | null | undefined>(undefined);
  const [song, setSong] = useState(music());
  const [busy, setBusy] = useState("");
  const [wrong, setWrong] = useState("");
  const [more, setMore] = useState(false);
  const [sure, setSure] = useState(false);
  const [see, setSee] = useState<{ id: string; games: { id: string; title: string }[] | null } | null>(null);
  const [now, setNow] = useState(new Date());
  const asking = useRef(false);
  const box = useRef<HTMLDivElement>(null);
  const look = async () => {
    if (asking.current) return;
    asking.current = true;
    const r = await show().catch(() => null);
    asking.current = false;
    setM((was) => (r && !r.error ? r : was && !was.error ? was : r));    // (one that doesn't answer once keeps what's shown)
    setSong(music() ? { ...music()! } : null);
  };
  useEffect(() => {
    look();
    const t = setInterval(() => { look(); setNow(new Date()); }, 10000);
    return () => clearInterval(t);
  }, []);
  const act = async (what: string, value: string, shown?: Partial<Menu>) => {
    setWrong(""); setBusy(what);
    const before = m;
    if (shown && m) setM({ ...m, ...shown });
    const r = await doIt(what, value).catch(() => ({ error: "It didn't answer. Try again." }));
    setBusy("");
    if (!r || r.error) { setWrong(r?.error || "It didn't answer. Try again."); if (before) setM(before); }
    await look();
  };
  const volume = useRef<any>(null);
  const loud = (at: number) => {
    if (!m?.sound) return;
    setM({ ...m, sound: { ...m.sound, at } });
    clearTimeout(volume.current);
    volume.current = setTimeout(() => { doIt("volume", String(at)).catch(() => {}); }, 120);
  };
  // LB and RB: the part before, or after.
  const part = (e: any) => {
    const by = e?.detail?.button === 5 ? -1 : e?.detail?.button === 6 ? 1 : 0;
    if (!by || !box.current) return;
    const firsts = [...box.current.querySelectorAll("[data-part]")].map((x) => x.querySelector<HTMLElement>(".bh-f, [tabindex]")).filter(Boolean) as HTMLElement[];
    const on = box.current.ownerDocument.activeElement;
    let at = firsts.findIndex((x, i) => on && x.compareDocumentPosition(on) & 4 && !(firsts[i + 1] && (firsts[i + 1] === on || firsts[i + 1].compareDocumentPosition(on) & 4)) || x === on);
    at = Math.max(0, Math.min(firsts.length - 1, at + by));
    firsts[at]?.focus();
    e.stopPropagation?.(); e.preventDefault?.();
  };
  if (m === undefined) return <div style={{ padding: "16px", color: C.soft }}>One moment</div>;
  if (!m || (!m.error && !m.on)) return <>{children}</>;
  const open = async (d: Device) => {
    if (see?.id === d.id) { setSee(null); return; }
    setSee({ id: d.id, games: null });
    const r = await gamesOf(d.id).catch(() => null);
    setSee({ id: d.id, games: r?.games || [] });
    if (!r || r.error) setWrong(r?.error || "That device didn't answer.");
  };
  return (
    <Focusable className="bh" onButtonDown={part} style={{ color: C.text, paddingBottom: "12px" }}>
      <style>{css}</style>
      <div ref={box}>
        <div style={{ textAlign: "right", fontSize: "12px", color: C.soft, padding: "0 10px 8px" }}>{clock(now)}{m.battery !== null && `, ${m.battery}%`}</div>
        {m.error && <Press name="It didn't say how things are" sub={m.error} says="Try again" act={look} />}
        {wrong && <div style={{ color: "#ff8a80", fontSize: "12px", padding: "0 10px 8px" }}>{wrong}</div>}
        <div data-part="">
          <Focusable flow-children="horizontal" style={{ display: "flex", gap: "8px", padding: "0 6px" }}>
            {m.remote && <Tile icon="cast" name="Remote play" says={busy === "remote" ? "One moment" : m.remote.says} on={m.remote.on} busy={busy === "remote"} act={() => !busy && act("remote", m.remote!.on ? "off" : "on")} />}
            {m.saves && <Tile icon="folder" name="Saves" says={m.saves.on ? "Follow you" : "Stay here"} on={m.saves.on} busy={busy === "saves"} act={() => !busy && act("saves", m.saves!.on ? "off" : "on")} />}
            <Tile icon="pc" name="Desktop" says={sure ? "Press again" : "Closes Steam"} on={sure} act={() => { if (sure) act("desktop", "now"); else { setSure(true); setTimeout(() => setSure(false), 6000); } }} />
          </Focusable>
        </div>
        <div data-part="">
          <Part name="This game" />
          {m.over !== null && (
            <Row name="Speed and heat over the game" stacked><Choice of={[["off", "Off"], ["small", "Small"], ["full", "Full"]]} at={m.over} pick={(v) => act("over", v, { over: v as Menu["over"] })} /></Row>
          )}
          {m.limit && (
            <Row name="Most frames a second" sub="Cooler and quieter below the top">
              <div style={{ flex: "none", minWidth: "96px" }}>
                <Dropdown rgOptions={limits(m.limit.at, m.limit.top).map((n) => ({ data: n, label: n ? String(n) : "No limit" }))} selectedOption={m.limit.at}
                  onChange={(o: any) => act("limit", String(o.data), { limit: { ...m.limit!, at: o.data } })} />
              </div>
            </Row>
          )}
          {m.fans && <Row name="Fans" stacked><Choice of={[["quiet", "Quiet"], ["balanced", "Balanced"], ["cool", "Cool"]]} at={m.fans.mode} pick={(v) => act("fans", v, { fans: { mode: v } })} /></Row>}
          {m.fixer && <Press name="Something wrong with this game?" sub="Look for a known fix" says="Look" act={() => act("fix", "now")} />}
        </div>
        {(!!m.devices?.length || m.server) && (
          <div data-part="">
            <Part name="Your devices" />
            {(m.devices || []).map((d) => (
              <div key={d.id}>
                {d.more ? <Press name={d.name} sub={d.says} says={see?.id === d.id ? "Close" : "See them"} act={() => open(d)} /> : <div style={line}><Words name={d.name} sub={d.says} /></div>}
                {see?.id === d.id && (see.games === null ? <div style={{ ...line, color: C.soft, fontSize: "12px" }}>One moment</div>
                  : see.games.map((g) => <Press key={g.id} name={g.title} says={busy === "get" ? "One moment" : "Get it"} act={() => !busy && act("get", `${d.id}/${g.id}`)} />))}
              </div>
            ))}
            {m.server && <Switch name="Home server" sub={busy === "server" ? "One moment" : m.server.says} on={m.server.on} busy={busy === "server"} act={(on) => act("server", on ? "on" : "off")} />}
          </div>
        )}
        {(m.sound || song) && (
          <div data-part="">
            <Part name="Sound" />
            {m.sound && <div style={{ padding: "0 8px" }}><SliderField label="Volume" description={m.sound.name} value={m.sound.off ? 0 : m.sound.at} min={0} max={100} step={5} showValue valueSuffix="%" bottomSeparator="none" onChange={loud} /></div>}
            {song && <Switch name="Music in the menus" sub="A game's own song while you look at it" on={song.enabled} act={(enabled) => { setMusic(enabled); setSong({ enabled }); }} />}
          </div>
        )}
        <div data-part=""><Part name="The rest" /><Press name="Stores, mods and memory" says={more ? "Close" : "Open"} act={() => setMore(!more)} /></div>
        {more && children}
        <div style={{ display: "flex", gap: "16px", padding: "14px 10px 0", fontSize: "12px", color: C.soft }}>
          {[["A", "Choose"], ["B", "Back to the game"], ["LB RB", "Next part"]].map(([k, v]) => <span key={k}><b style={{ color: C.text }}>{k}</b> {v}</span>)}
        </div>
      </div>
    </Focusable>
  );
}
