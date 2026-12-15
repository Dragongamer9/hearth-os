// CI only (decky-hearth-pilot.yml): draws Hearth Pilot's real Quick Access panel (src/index.tsx) in a plain browser
// over a stand-in game, with stand-ins for Decky (mock/), and saves pictures: one per scene, and the board's scene next
// to the approved board (docs/mockups/hearth-pilot/hh.png). Steam isn't involved, and Hearth Pilot isn't run.
// Usage: HEARTH_ROOT=<repo> node render-panel.mjs OUTDIR   (needs esbuild, react, react-dom, react-icons, playwright next to it)
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { chromium } from "playwright";

const here = dirname(fileURLToPath(import.meta.url));
const root = process.env.HEARTH_ROOT || join(here, "..", "..", "..");
const mock = join(root, "hosts/decky-hearth-pilot/tests/mock");
const out = process.argv[2] || "shots";
mkdirSync(out, { recursive: true });
const res = await build({
  entryPoints: [join(mock, "entry.jsx")], bundle: true, write: false, format: "iife", jsx: "automatic", target: "es2020",
  alias: { "@decky/ui": join(mock, "stub-ui.jsx"), "@decky/api": join(mock, "stub-api.js"), react: join(here, "node_modules/react"),
           "react-dom": join(here, "node_modules/react-dom"), "react-icons": join(here, "node_modules/react-icons") },
  nodePaths: [join(here, "node_modules")], define: { "process.env.NODE_ENV": '"production"' }, logLevel: "warning",
});
const css = `body{margin:0;width:1280px;height:800px;overflow:hidden;position:relative;background:#1d0c14;font-family:"Inter","Noto Sans",Arial,sans-serif;color:#f2ecf0}
.game{position:absolute;inset:0;background:radial-gradient(ellipse 40% 45% at 40% 40%,#7a5a2e,#2a1219 70%,#1d0c14)}.game h1{position:absolute;left:60px;top:300px;margin:0;font-size:40px;color:rgba(255,255,255,.55)}
.note{position:absolute;bottom:10px;left:20px;font-size:11px;color:#8a7680}
.qam{position:absolute;right:0;top:0;bottom:0;width:460px;display:flex;background:rgba(30,14,22,.97);box-shadow:-8px 0 30px rgba(0,0,0,.5);z-index:5}
.qam-tabs{width:58px;background:#160910;display:flex;flex-direction:column;align-items:center;padding-top:12px;gap:6px}
.qam-tab{width:40px;height:40px;border-radius:8px;display:flex;align-items:center;justify-content:center;color:#a8939d;font-size:18px}.qam-tab.on{background:#4a2d3a;color:#fff}
.qam-body{flex:1;display:flex;flex-direction:column;min-width:0}.qam-title{font-size:18px;font-weight:700;padding:16px 16px 8px}
.ScrollPanel{padding:0 12px 0;flex:1;display:flex;flex-direction:column;overflow:hidden}.ScrollPanel>div{flex:1}.qam-section{margin-bottom:6px}.qam-section-title{font-size:12px;font-weight:700;text-transform:uppercase;letter-spacing:.08em;color:#c9b8c1;padding:10px 4px 6px}
.qam-row{padding:3px 4px}.qam-focusable{display:flex}.Text{font-size:14px}
.DialogButton{border:none;color:#f2ecf0;background:rgba(255,255,255,.1);border-radius:6px;font:inherit;padding:8px 10px;cursor:pointer}.DialogButton:disabled{opacity:.45}
.gpfocus{outline:2px solid #fff;outline-offset:2px}`;
const page0 = (scene) => `<!doctype html><html><head><meta charset="utf-8"><style>${css}</style></head><body>
<div class="game"><h1>Your game</h1></div><div class="note">Stand-in game and Quick Access frame (not Steam itself)</div><div id="root"></div>
<script>window.HP_SCENE=${JSON.stringify(scene)};</script><script>${res.outputFiles[0].text}</script></body></html>`;
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
const focus = (sel) => page.evaluate((s) => { document.querySelectorAll(".gpfocus").forEach((x) => x.classList.remove("gpfocus")); document.querySelector(s)?.classList.add("gpfocus"); }, sel);
// [picture, scene, what to do, what it must show]
const shots = [
  ["hearth-pilot-panel", "board", () => focus(".hp-mic"), ["Hearth Pilot", "Balanced · heard on this device", "Hold View + Guide to talk", "or press A here", "Try",
    "“Turn the brightness down and the fan to quiet”", "“Grab the coins on this level”", "“Repeat that combo 20 times”", "Last", "Set brightness 40 %, fan Quiet · 0.3 s · no AI", "B Back", "Take over: touch the sticks"]],
  ["hearth-pilot-panel-try", "board", () => focus(".hp-try"), ["“Turn the brightness down and the fan to quiet”"]],
  ["hearth-pilot-panel-listening", "listening", () => focus(".hp-mic"), ["“turn the brightness down”", "Stop", "Free again once it’s done, or press Stop."]],
  ["hearth-pilot-panel-working", "working", () => {}, ["Playing: 7 of 12 coins", "Stop"]],
  ["hearth-pilot-panel-asking", "asking", () => {}, ["Delete 12 clips for good?", "4.1 GB, from before November", "Delete", "Keep them"]],
  ["hearth-pilot-panel-nochord", "nochord", () => focus(".hp-mic"), ["Press A to talk", "View + Guide is off in Hearth Pilot’s settings"]],
  ["hearth-pilot-panel-missing", "missing", () => {}, ["Not installed", "Hearth Pilot isn’t installed.", "Get Hearth Pilot from the Hearth Store in Desktop Mode first.", "Nothing yet: what it does shows here."]],
];
for (const [name, scene, act, wants] of shots) {
  await page.setContent(page0(scene));
  await page.waitForTimeout(900);
  await act();
  await page.waitForTimeout(200);
  const text = (await page.evaluate(() => document.body.innerText)).replace(/\s+/g, " ");
  for (const w of wants) if (!text.toLowerCase().includes(w.toLowerCase())) errors.push(`${name}: doesn't show "${w}"`);
  await page.screenshot({ path: join(out, name + ".png") });
  console.log("drew " + name);
}
// Every control does something: pressing each sends what it says (red flag 17).
await page.setContent(page0("board"));
await page.waitForTimeout(900);
await page.click(".hp-mic");
await page.click(".hp-try");
await page.waitForTimeout(200);
const calls = await page.evaluate(() => window.HP_CALLS.filter((c) => c[0] !== "state" && c[0] !== "hearth_os"));
if (JSON.stringify(calls) !== JSON.stringify([["talk"], ["say", "Turn the brightness down and the fan to quiet"]])) errors.push("pressing the mic and a Try line sent " + JSON.stringify(calls));
// The board's scene beside the approved board.
const board = readFileSync(join(root, "docs/mockups/hearth-pilot/hh.png")).toString("base64");
const ours = readFileSync(join(out, "hearth-pilot-panel.png")).toString("base64");
const side = await browser.newPage({ viewport: { width: 2580, height: 860 } });
await side.setContent(`<body style="margin:0;background:#111;color:#ddd;font:15px Arial;display:flex;gap:20px;padding:10px">
<div><div style="height:30px">The approved board (hh)</div><img src="data:image/png;base64,${board}" width="1280" height="800"></div>
<div><div style="height:30px">What was built (the real panel, src/index.tsx)</div><img src="data:image/png;base64,${ours}" width="1280" height="800"></div></body>`);
await side.screenshot({ path: join(out, "hearth-pilot-panel-beside-board.png") });
await browser.close();
writeFileSync(join(out, "README.txt"), "Hearth Pilot's Game Mode panel over stand-ins; hearth-pilot-panel-beside-board.png is next to the approved board.\n");
if (errors.length) { console.log("::error title=Hearth Pilot panel::" + errors.join(" | ")); process.exit(1); }
console.log("::notice title=Hearth Pilot panel::" + shots.length + " pictures, every line of the board shown, and the mic and Try lines send what they say");
