// Quick Access › Performance · Hearth Memory (board 02 of docs/mockups/hearth-memory: "IN GAME MODE: Quick settings ›
// Performance shows the limit and how much graphics is using"): read live from the graphics driver and this start's
// options by main.py memory_brief, asked every 2 seconds only while this section is on screen. Nothing here changes a
// setting: Open Hearth Memory to change the limit.
import { ButtonItem, PanelSection, PanelSectionRow, staticClasses } from "@decky/ui";
import { callable } from "@decky/api";
import { useEffect, useState } from "react";

export interface MemoryBrief {
  on: boolean;
  kind: "apu" | "card" | "";
  limit: number | null;
  using: number | null;
  next: number | null;
  card: number | null;
}

const brief = callable<[], MemoryBrief | null>("memory_brief");
const openApp = callable<[], boolean>("memory_open");
const gb = (b: number | null | undefined) => (b === null || b === undefined ? "–" : `${(b / 1073741824).toFixed(1)} GB`);

/** The lines the section shows, from one brief: [label, value]. Exported for the panel's test. */
export function memoryLines(b: MemoryBrief): [string, string][] {
  const out: [string, string][] = [];
  if (b.limit !== null) out.push([b.kind === "apu" ? "Graphics may use up to" : "Games may borrow up to", gb(b.limit)]);
  if (b.using !== null) out.push([b.kind === "apu" ? "Graphics is using" : "Borrowed now", gb(b.using)]);
  if (b.card !== null) out.push(["RAM's overflow on the card", gb(b.card)]);
  if (b.next !== null) out.push(["After a restart", b.next ? `up to ${b.next} GB more RAM` : "Linux's own limit"]);
  return out;
}

export function MemorySection() {
  const [b, setB] = useState<MemoryBrief | null>(null);
  useEffect(() => {
    let alive = true;
    const tick = () => brief().then((x) => { if (alive) setB(x); }).catch(() => {});
    tick();
    const t = setInterval(tick, 2000);
    return () => { alive = false; clearInterval(t); };
  }, []);
  if (!b) return null;
  const lines = memoryLines(b);
  return (
    <PanelSection title="Performance · Hearth Memory">
      {!b.on && <PanelSectionRow><div className={staticClasses.Text} style={{ fontSize: 12 }}>Hearth Memory is off.</div></PanelSectionRow>}
      {lines.map(([k, v]) => (
        <PanelSectionRow key={k}>
          <div className={staticClasses.Text} style={{ display: "flex", justifyContent: "space-between", fontSize: 13 }}><span>{k}</span><b>{v}</b></div>
        </PanelSectionRow>
      ))}
      {!lines.length && <PanelSectionRow><div className={staticClasses.Text} style={{ fontSize: 12 }}>This device's graphics don't say how much memory they may use.</div></PanelSectionRow>}
      <PanelSectionRow>
        <ButtonItem layout="below" onClick={() => openApp()} description="Change the limit and what borrows from what">Open Hearth Memory</ButtonItem>
      </PanelSectionRow>
    </PanelSection>
  );
}
