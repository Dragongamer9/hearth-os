// Hearth Pilot in Steam Game Mode's Quick Access (board "hh", docs/mockups/hearth-pilot/hh.png; docs/PILOT.md). The
// game keeps running: you hold View + Guide (or press A on the big button here) and say what you want done. The panel
// only shows what Hearth Pilot is doing; the work is the Hearth Pilot app's (main.py). src/hearth-only.tsx must be an
// exact copy of hosts/decky-shared/hearth-only.tsx.
import { DialogButton, Focusable, PanelSection, PanelSectionRow, staticClasses } from "@decky/ui";
import { callable, definePlugin } from "@decky/api";
import { FaMicrophone } from "react-icons/fa";
import { CSSProperties, useEffect, useRef, useState } from "react";
import { HearthOnly } from "./hearth-only";

type Ask = { question: string; detail: string; yes: string; no: string };
type Now = { phase: string; heard: string; said: string; step: string; ask: Ask | null; playing: boolean };
type State = { have: boolean; speed: string; chord: boolean; last: string; running: boolean; now: Now };
type Done = { ok: boolean; why?: string };

const getState = callable<[], State>("state");
const talk = callable<[], Done>("talk");
const say = callable<[string], Done>("say");
const stop = callable<[], Done>("stop");
const answer = callable<[boolean], Done>("answer");

// The board's three things to say (TRY): pressing one does it, the same as saying it.
export const TRY = ["Turn the brightness down and the fan to quiet", "Grab the coins on this level", "Repeat that combo 20 times"];
const ORANGE = "linear-gradient(160deg,#ffb36b,#f0782f 60%,#e0602a)";
const PILL: CSSProperties = { background: "#f4f4f4", color: "#111", borderRadius: 9, padding: "1px 7px", fontSize: 13, fontWeight: 700 };
const A: CSSProperties = { background: "#4cc76b", color: "#08140b", borderRadius: 11, width: 22, height: 22, display: "inline-flex", alignItems: "center", justifyContent: "center", fontSize: 12, fontWeight: 800, margin: "0 4px" };
const B: CSSProperties = { ...A, background: "#f2626b", color: "#2a0507" };
const CARD: CSSProperties = { border: "1px solid rgba(255,255,255,.22)", borderRadius: 14, background: "rgba(255,255,255,.07)", padding: "16px 12px 14px", display: "flex", flexDirection: "column", alignItems: "center", gap: 8 };

// What the card says while Hearth Pilot works (the now-file's phase, engine.rs now_json).
export function busyLine(n: Now): string {
  switch (n.phase) {
    case "listening": return n.heard ? `“${n.heard}”` : "Listening…";
    case "thinking": return n.heard ? `Working out “${n.heard}”` : "Working it out…";
    case "working": return n.step || n.said || "Working…";
    case "playing": return n.step || "Playing";
    case "asking": return n.ask?.question || "It needs your yes";
    case "done": return n.said || n.step || "Done";
    case "problem": return n.said || "That didn’t work.";
    default: return "";
  }
}
export const busy = (n: Now) => ["listening", "thinking", "working", "asking", "playing"].includes(n.phase);

function MicTile({ size }: { size: number }) {
  return (
    <div style={{ width: size, height: size, borderRadius: size * 0.27, background: ORANGE, display: "flex", alignItems: "center", justifyContent: "center", flex: "none", color: "#fff" }}>
      <FaMicrophone size={size * 0.45} />
    </div>
  );
}

function Panel() {
  const [s, setS] = useState<State | null>(null);
  const [why, setWhy] = useState("");
  const alive = useRef(true);
  const refresh = () => getState().then((v) => { if (alive.current) setS(v); }).catch(() => {});
  useEffect(() => {
    alive.current = true;
    refresh();
    // only while the panel is open, and only twice a second: nothing runs when it's closed
    const t = setInterval(refresh, 500);
    return () => { alive.current = false; clearInterval(t); };
  }, []);
  const run = (p: Promise<Done>) => {
    setWhy("");
    p.then((r) => { if (r && !r.ok) setWhy(r.why || "That didn’t work."); refresh(); }).catch(() => setWhy("Hearth Pilot didn’t answer. Try again in a moment."));
  };
  if (!s) return <PanelSection><PanelSectionRow><div style={{ color: "#9aa3ad", fontSize: 13 }}>Looking for Hearth Pilot…</div></PanelSectionRow></PanelSection>;
  const n = s.now;
  const working = busy(n);
  const missing = !s.have;
  const off = "Get Hearth Pilot from the Hearth Store in Desktop Mode first.";
  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: "100%" }}>
      <PanelSection>
        <PanelSectionRow>
          <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
            <MicTile size={42} />
            <div>
              <div style={{ fontWeight: 700, fontSize: 17 }}>Hearth Pilot</div>
              <div style={{ color: "#b9b0b8", fontSize: 13 }}>{missing ? "Not installed" : `${s.speed} · heard on this device`}</div>
            </div>
          </div>
        </PanelSectionRow>
        <PanelSectionRow>
          <Focusable style={CARD}>
            <DialogButton className="hp-mic" disabled={missing} onClick={() => run(working ? stop() : talk())}
              style={{ width: 74, height: 74, minWidth: 74, borderRadius: 37, padding: 0, background: ORANGE, boxShadow: "0 0 0 6px rgba(240,120,47,.28)", color: "#fff", display: "flex", alignItems: "center", justifyContent: "center", opacity: missing ? 0.45 : 1 }}>
              {working ? <span style={{ fontSize: 13, fontWeight: 800 }}>Stop</span> : <FaMicrophone size={30} />}
            </DialogButton>
            {missing ? (
              <div style={{ textAlign: "center", fontSize: 13, color: "#d8cfd6" }}>Hearth Pilot isn’t installed. {off}</div>
            ) : working || n.phase === "done" || n.phase === "problem" ? (
              <div className="hp-now" style={{ textAlign: "center", fontSize: 14, fontWeight: 600 }}>{busyLine(n)}</div>
            ) : (
              <>
                <div style={{ fontSize: 15, fontWeight: 700, display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap", justifyContent: "center" }}>
                  {s.chord ? <>Hold <span style={PILL}>View</span> + <span style={PILL}>Guide</span> to talk</> : <>Press <span style={A}>A</span> to talk</>}
                </div>
                <div style={{ fontSize: 13, color: "#cfc6cd" }}>
                  {s.chord ? <>or press <span style={A}>A</span> here</> : "View + Guide is off in Hearth Pilot’s settings"}
                </div>
              </>
            )}
            {n.phase === "asking" && n.ask ? (
              <>
                {n.ask.detail ? <div style={{ fontSize: 12, color: "#cfc6cd", textAlign: "center" }}>{n.ask.detail}</div> : null}
                <Focusable style={{ display: "flex", gap: 8, width: "100%" }}>
                  <DialogButton style={{ flex: 1, minWidth: 0 }} onClick={() => run(answer(true))}>{n.ask.yes}</DialogButton>
                  <DialogButton style={{ flex: 1, minWidth: 0 }} onClick={() => run(answer(false))}>{n.ask.no}</DialogButton>
                </Focusable>
              </>
            ) : null}
          </Focusable>
        </PanelSectionRow>
        {why ? (
          <PanelSectionRow>
            <Focusable style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ color: "#ffb4a8", fontSize: 13 }}>{why}</div>
              <DialogButton onClick={() => { setWhy(""); refresh(); }}>Try again</DialogButton>
            </Focusable>
          </PanelSectionRow>
        ) : null}
      </PanelSection>
      <PanelSection title="Try">
        {TRY.map((t) => (
          <PanelSectionRow key={t}>
            <DialogButton className="hp-try" disabled={missing || working} onClick={() => run(say(t))}
              style={{ width: "100%", textAlign: "left", padding: "8px 12px", fontSize: 13, borderRadius: 10, border: "1px solid rgba(255,255,255,.28)" }}>
              “{t}”
            </DialogButton>
          </PanelSectionRow>
        ))}
        {missing ? <PanelSectionRow><div style={{ fontSize: 12, color: "#9aa3ad" }}>{off}</div></PanelSectionRow>
          : working ? <PanelSectionRow><div style={{ fontSize: 12, color: "#9aa3ad" }}>Free again once it’s done, or press Stop.</div></PanelSectionRow> : null}
      </PanelSection>
      <PanelSection title="Last">
        <PanelSectionRow><div className="hp-last" style={{ fontSize: 13 }}>{s.last || "Nothing yet: what it does shows here."}</div></PanelSectionRow>
      </PanelSection>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: "18px 16px 10px", marginTop: "auto", fontSize: 13 }}>
        <span style={{ display: "flex", alignItems: "center" }}><span style={B}>B</span> Back</span>
        <span style={{ color: "#b9b0b8" }}>Take over: touch the sticks</span>
      </div>
    </div>
  );
}

export default definePlugin(() => ({
  name: "Hearth Pilot",
  titleView: <div className={staticClasses.Title}>Hearth Pilot</div>,
  content: <HearthOnly name="Hearth Pilot" what="Say what you want done while your game keeps running."><Panel /></HearthOnly>,
  icon: <FaMicrophone />,
}));
