// CI only (render-panel.mjs): a stand-in for @decky/ui so Hearth Sync's real Quick Access panel can be drawn in a plain
// browser, roughly the way Steam draws these building blocks (render-panel.mjs styles the classes).
import { createElement as h } from "react";

export const staticClasses = { Text: "Text", Title: "Title" };
export const Navigation = { NavigateToExternalWeb: (u) => { window.HO_OPENED = u; } };
export const PanelSection = (p) => h("div", { className: "qam-section" }, p.title ? h("div", { className: "qam-section-title" }, p.title) : null, p.children);
export const PanelSectionRow = (p) => h("div", { className: "qam-row" }, p.children);
export const ToggleField = (p) => h("div", { className: "qam-field" },
  h("div", { className: "qam-line" }, h("span", { className: "qam-label" }, p.label), h("span", { className: "qam-switch" + (p.checked ? " on" : "") }, h("i"))),
  p.description ? h("div", { className: "qam-desc" }, p.description) : null);
export const ButtonItem = (p) => h("div", { className: "qam-field" },
  h("button", { className: "DialogButton qam-btn", onClick: p.onClick, disabled: !!p.disabled }, p.children),
  p.description ? h("div", { className: "qam-desc" }, p.description) : null);
export const ProgressBarWithInfo = (p) => h("div", { className: "qam-field" },
  h("div", { className: "qam-line" }, h("span", { className: "qam-label" }, p.label), h("span", { className: "qam-desc" }, p.sOperationText || "")),
  h("div", { style: { height: 6, background: "#2a3440", borderRadius: 3, margin: "6px 0" } }, h("div", { style: { width: `${p.nProgress || 0}%`, height: 6, background: "#1a9fff", borderRadius: 3 } })),
  p.description ? h("div", { className: "qam-desc" }, p.description) : null);
// Brackhorn's page (src/menu.tsx): what a controller can land on, Steam's drop-down and its slider.
export const Focusable = ({ onActivate, onClick, onButtonDown, focusClassName, "flow-children": _f, children, ...p }) => h("div", { ...p, tabIndex: onActivate ? 0 : undefined, onClick }, children);
export const Dropdown = (p) => h("div", { className: "bh-f", tabIndex: 0, style: { background: "#3f3f44", borderRadius: 14, padding: "5px 13px", fontSize: 12, fontWeight: 600, textAlign: "center" } }, `${(p.rgOptions.find((o) => o.data === p.selectedOption) || {}).label} ▾`);
export const SliderField = (p) => h("div", { className: "qam-field", style: { display: "flex", flexDirection: "row", alignItems: "center", gap: 12 } },
  h("div", { style: { flex: 1 } }, h("div", { style: { fontSize: 14, fontWeight: 600 } }, p.label), h("div", { className: "qam-desc" }, p.description)),
  h("div", { style: { width: 130, height: 4, borderRadius: 2, background: `linear-gradient(90deg,#ff6a13 ${p.value}%,#4a4a4e ${p.value}%)` } }), h("span", { style: { fontSize: 13, width: 40, textAlign: "right" } }, `${p.value}${p.valueSuffix || ""}`));
