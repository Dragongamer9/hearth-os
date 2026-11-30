// Quick Access › Mods (the Mod Manager's board 7, docs/mockups/mod-manager/07-game-mode.png: "QUICK ACCESS ON THE
// ALLY · MODS"): downloads with their progress, a modlist's files to fetch, updates waiting and a crash with its fix
// ready. The Mod Manager answers (main.py mods_status: `hearth-mods --quick-access`), asked every few seconds only
// while this section is on screen; each line opens the Mod Manager at its page, in its controller view.
import { ButtonItem, PanelSection, PanelSectionRow, ProgressBarWithInfo, staticClasses } from "@decky/ui";
import { callable } from "@decky/api";
import { useEffect, useState } from "react";

export interface ModsState {
  downloads: { name: string; done: number; size: number; state: string }[];
  fetch: { list: string; files: number }[];
  updates: number;
  firstUpdate: string | null;
  crash: { game: string; fixReady: boolean; ago: number } | null;
}

const modsStatus = callable<[], ModsState | null>("mods_status");
const modsOpen = callable<[page: string], boolean>("mods_open");

const mb = (b: number) => (b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${Math.round(b / 1048576)} MB`);
const ago = (s: number) => (s < 3600 ? `${Math.max(1, Math.round(s / 60))} min ago` : s < 86400 ? `${Math.round(s / 3600)} h ago` : `${Math.round(s / 86400)} d ago`);

/** The lines the section shows, in its order (kept apart so the tests can check them). */
export function modsLines(m: ModsState): { kind: string; text: string; sub: string; pct: number | null; page: string }[] {
  const out: { kind: string; text: string; sub: string; pct: number | null; page: string }[] = [];
  for (const d of m.downloads || []) {
    const pct = d.size > 0 ? Math.min(100, Math.round((100 * d.done) / d.size)) : 0;
    out.push({ kind: "download", text: d.name, sub: d.state === "needs-link" ? "press Mod Manager Download on its page" : `${pct}% · ${mb(d.done)} of ${mb(d.size)}`, pct: d.state === "needs-link" ? null : pct, page: "downloads" });
  }
  for (const f of m.fetch || []) out.push({ kind: "fetch", text: `${f.list} modlist`, sub: `${f.files} file${f.files === 1 ? "" : "s"} to fetch`, pct: null, page: "modlists" });
  if (m.updates > 0) out.push({ kind: "updates", text: m.firstUpdate || "Mod updates", sub: m.updates === 1 ? "1 update" : `${m.updates} updates`, pct: null, page: "updates" });
  if (m.crash) out.push({ kind: "crash", text: `${m.crash.game} crashed ${ago(m.crash.ago)}`, sub: m.crash.fixReady ? "fix ready" : "looking at it", pct: null, page: "crashes" });
  return out;
}

export function ModsSection() {
  const [m, setM] = useState<ModsState | null>(null);
  useEffect(() => {
    let on = true;
    const ask = () => modsStatus().then((v) => on && setM(v)).catch(() => {});
    ask();
    const t = setInterval(ask, 3000);
    return () => { on = false; clearInterval(t); };
  }, []);
  if (m === null) return null;
  const lines = modsLines(m);
  return (
    <PanelSection title="Mods">
      {!lines.length && <PanelSectionRow><div className={staticClasses.Text}>Nothing downloading · no updates · no crashes.</div></PanelSectionRow>}
      {lines.map((l, i) => (
        <PanelSectionRow key={i}>
          {l.pct !== null ? (
            <ProgressBarWithInfo label={l.text} description={l.sub} nProgress={l.pct} sOperationText={`${l.pct}%`} />
          ) : (
            <ButtonItem layout="below" description={l.sub} onClick={() => modsOpen(l.page)}>
              <span style={{ color: l.kind === "crash" ? "#ffb37a" : l.kind === "fetch" ? "#f2c14e" : undefined }}>{l.text}</span>
            </ButtonItem>
          )}
        </PanelSectionRow>
      ))}
      <PanelSectionRow>
        <ButtonItem layout="below" onClick={() => modsOpen("every")}>Open the Mod Manager</ButtonItem>
      </PanelSectionRow>
    </PanelSection>
  );
}
