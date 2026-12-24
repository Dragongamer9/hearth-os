/* Hearth's own looks on the TV (docs/mockups/hearth-tv-match-hearth; the owner, Dec 24: "Same with Hearth TV", "Build
   both, start on Arcade"): Arcade, Glass and Solid, the same colors as on the PC and in the truck. "own" is any of the
   Hearth OS palettes the TV had before (tv.js applyLook). The rules for settings are here too, without a TV, so
   test/looks.test.js can check them:
   - hearthLook "arcade" | "glass" | "solid" | "own"
   - hearthMoved: Hearth's look has come up once; styleBefore: what the TV had, for the one press back
   - followPc (on), followPcId, wallpaper "" (the PC's while Follow is on, else the look's own) | "look" | "pc" | one of the TV's own choices */
(function (root, make) { if (typeof module === 'object' && module.exports) module.exports = make(); else root.HearthTVLooks = make(); })(this, function () {
  'use strict';
  // --bg..--danger are the names every screen already uses; --edge is a panel's edge, --cell a card inside a panel.
  var LOOKS = {
    arcade: {
      label: 'Arcade', font: "'Chakra Petch', Inter, 'Noto Sans', Roboto, sans-serif",
      dark: {
        '--bg': '#0d0b16', '--bg2': '#120f20', '--panel': '#1a1628', '--panel2': '#1f1a31', '--panel3': '#2c2544', '--line': '#3b3259', '--text': '#f4f1ff', '--muted': '#b3adcf', '--soft': '#d8d3ea',
        '--acc': '#ff2e88', '--focus': '#5fe6fa', '--ink': '#1b0010', '--ok': '#6fe08a', '--warn': '#ffb14a', '--danger': '#ff5a5f', '--dangerText': '#ff9a9d', '--track': '#2c2544', '--edge2': '#23d3ee', '--btnLine': '#5a4d86', '--barBg': '#0a0812'
      },
      light: {
        '--bg': '#f1edfb', '--bg2': '#e8e2f6', '--panel': '#ffffff', '--panel2': '#ebe5f8', '--panel3': '#dcd3f0', '--line': '#c9bde6', '--text': '#17112b', '--muted': '#574d78', '--soft': '#352b55',
        '--acc': '#ff2e88', '--focus': '#066e86', '--ink': '#1b0010', '--ok': '#15703a', '--warn': '#8a5200', '--danger': '#c2222b', '--dangerText': '#a81820', '--track': '#d3c9ea', '--edge2': '#0fa5c0', '--btnLine': '#a897d4', '--barBg': '#ffffff'
      }
    },
    glass: {
      label: 'Glass', font: "Inter, 'Noto Sans', Roboto, sans-serif",
      dark: {
        '--bg': '#24103f', '--bg2': 'rgba(24,12,54,.5)', '--panel': 'rgba(24,12,54,.42)', '--panel2': 'rgba(255,255,255,.14)', '--panel3': 'rgba(255,255,255,.24)', '--line': 'rgba(255,255,255,.26)', '--text': '#ffffff', '--muted': 'rgba(255,255,255,.82)', '--soft': 'rgba(255,255,255,.9)',
        '--acc': '#ff8a4c', '--focus': '#ffd9c2', '--ink': '#2a0d02', '--ok': '#a5f3b8', '--warn': '#ffd27a', '--danger': '#ff7a7f', '--dangerText': '#ffc2c4', '--track': 'rgba(255,255,255,.22)', '--edge2': '#ffffff', '--btnLine': 'rgba(255,255,255,.42)', '--barBg': 'rgba(24,12,54,.42)'
      },
      light: {
        '--bg': '#efe8fa', '--bg2': 'rgba(255,255,255,.5)', '--panel': 'rgba(255,255,255,.62)', '--panel2': 'rgba(255,255,255,.72)', '--panel3': 'rgba(120,80,180,.24)', '--line': 'rgba(70,40,120,.24)', '--text': '#1d1033', '--muted': '#4c3d6b', '--soft': '#35264f',
        '--acc': '#ff8a4c', '--focus': '#9a3a08', '--ink': '#2a0d02', '--ok': '#14693a', '--warn': '#7f4d00', '--danger': '#c2222b', '--dangerText': '#a81820', '--track': 'rgba(70,40,120,.2)', '--edge2': '#ffffff', '--btnLine': 'rgba(70,40,120,.36)', '--barBg': 'rgba(255,255,255,.62)'
      }
    },
    solid: {
      label: 'Solid', font: "Inter, 'Noto Sans', Roboto, sans-serif",
      dark: {
        '--bg': '#14171d', '--bg2': '#1a1e26', '--panel': '#20252f', '--panel2': '#282e3a', '--panel3': '#343b49', '--line': '#3c4454', '--text': '#f1f3f7', '--muted': '#a2aaba', '--soft': '#cfd5e0',
        '--acc': '#ff8a3d', '--focus': '#ffd166', '--ink': '#2a1206', '--ok': '#7fd69b', '--warn': '#f0c06a', '--danger': '#ff6b6b', '--dangerText': '#ff9d9d', '--track': '#343b49', '--edge2': '#3c4454', '--btnLine': '#5b6577', '--barBg': '#1a1e26'
      },
      light: {
        '--bg': '#eef0f4', '--bg2': '#e3e7ee', '--panel': '#ffffff', '--panel2': '#e6eaf1', '--panel3': '#d3dae6', '--line': '#c3cbd9', '--text': '#14181f', '--muted': '#4d5666', '--soft': '#2f3744',
        '--acc': '#ff8a3d', '--focus': '#8a4300', '--ink': '#2a1206', '--ok': '#14693a', '--warn': '#7f4d00', '--danger': '#c2222b', '--dangerText': '#a81820', '--track': '#ccd4e1', '--edge2': '#c3cbd9', '--btnLine': '#a4aebf', '--barBg': '#ffffff'
      }
    }
  };
  /** Black or white, whichever is easier to read on [hex]. */
  function inkOn(hex) {
    var m = /^#?([0-9a-f]{6})$/i.exec(hex || ''); if (!m) return '#12060c';
    var v = [0, 2, 4].map(function (i) { var c = parseInt(m[1].substr(i, 2), 16) / 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); });
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2] > 0.18 ? '#12060c' : '#ffffff';
  }
  /** Hearth's look comes up once, keeping what the TV had: what to change in the settings, or null when it has already. */
  function moveToHearth(raw) {
    raw = raw || {};
    if (raw.hearthMoved) return null;
    var p = { hearthMoved: true, hearthLook: 'arcade' };
    // A TV that's new (setup not done) has nothing to go back to.
    if (raw.setupDone) {
      p.styleBefore = { accent: raw.accent || '', wallpaper: raw.wallpaper || '', mode: raw.mode || 'dark' };
      p.accent = ''; p.wallpaper = ''; p.mode = 'dark';
    }
    return p;
  }
  /** One press: the palette, accent, wallpaper and light or dark from before Hearth's look; null when there's nothing kept. */
  function backToBefore(raw) {
    var b = raw && raw.styleBefore; if (!b || typeof b !== 'object') return null;
    return { hearthLook: 'own', accent: b.accent || '', wallpaper: b.wallpaper || '', mode: b.mode || 'dark', followPc: false, styleBefore: null };
  }
  /** What's drawn: the TV's own choices, or the PC's while Follow my PC is on and the PC has been read
      (pc = { look, dark, accent, wallpaper }; look null when the PC wears one the TV doesn't have: its colors still come). */
  function effective(s, pc) {
    var e = { look: LOOKS[s.hearthLook] ? s.hearthLook : s.hearthLook === 'own' ? 'own' : 'arcade', mode: s.mode === 'light' ? 'light' : 'dark', accent: s.accent || '', wallpaper: s.wallpaper || '' };
    if (s.followPc !== false && pc) {
      if (LOOKS[pc.look]) e.look = pc.look;
      e.mode = pc.dark === false ? 'light' : 'dark';
      e.accent = pc.accent || '';
      if (!e.wallpaper) e.wallpaper = 'pc';   // the PC's too, until one is picked here ("look": the look's own)
    }
    return e;
  }
  /** Every color of one look, with the accent picked on it. */
  function vars(look, mode, accent) {
    var L = LOOKS[look]; if (!L) return null;
    var v = {}, from = L[mode === 'light' ? 'light' : 'dark']; Object.keys(from).forEach(function (k) { v[k] = from[k]; });
    if (/^#[0-9a-f]{6}$/i.test(accent || '')) { v['--acc'] = accent; v['--ink'] = inkOn(accent); }
    // The accent lighter (Glass's buttons) and as a glow (Arcade's lines): worked out here, an older TV can't mix colors in CSS.
    var a = [1, 3, 5].map(function (i) { return parseInt(v['--acc'].substr(i, 2), 16); });
    v['--accLight'] = 'rgb(' + a.map(function (c) { return Math.round(c * 0.62 + 255 * 0.38); }).join(',') + ')';
    v['--accGlow'] = 'rgba(' + a.join(',') + ',.65)'; v['--accSoft'] = 'rgba(' + a.join(',') + ',.2)';
    v['--font'] = L.font;
    return v;
  }
  return { LOOKS: LOOKS, inkOn: inkOn, moveToHearth: moveToHearth, backToBefore: backToBefore, effective: effective, vars: vars };
});
