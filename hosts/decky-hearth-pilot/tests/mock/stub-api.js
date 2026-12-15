// CI only (render-panel.mjs): a stand-in for @decky/api. window.HP_SCENE picks what Hearth Pilot is doing: board (as
// the board shows it), listening, working, asking, missing (the app isn't installed), nochord (View + Guide turned off).
const S = () => window.HP_SCENE || "board";
const idle = { phase: "idle", heard: "", said: "", step: "", ask: null, playing: false };
const nows = {
  listening: { ...idle, phase: "listening", heard: "turn the brightness down" },
  working: { ...idle, phase: "working", heard: "grab the coins on this level", step: "Playing: 7 of 12 coins" , playing: true },
  asking: { ...idle, phase: "asking", heard: "delete the old clips", step: "Found 12 clips", ask: { question: "Delete 12 clips for good?", detail: "4.1 GB, from before November", yes: "Delete", no: "Keep them" } },
};
const state = () => ({ have: S() !== "missing", speed: "Balanced", chord: S() !== "nochord", running: S() in nows,
  last: S() === "missing" ? "" : "Set brightness 40 %, fan Quiet · 0.3 s · no AI", now: nows[S()] || idle });
window.HP_CALLS = [];
const handlers = { state, hearth_os: () => ({ ok: true }), talk: () => ({ ok: true }), say: () => ({ ok: true }), stop: () => ({ ok: true }), answer: () => ({ ok: true }) };
export function callable(name) { return async (...a) => { window.HP_CALLS.push([name, ...a]); return handlers[name] ? handlers[name](...a) : null; }; }
export function definePlugin(f) { return f; }
