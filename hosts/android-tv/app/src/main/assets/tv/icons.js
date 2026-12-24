/* Hearth's own icons, the same drawings as on the PC and in the truck (the approved mockups' gen/build.py).
   hearthTV.ic('home', 32) is the picture as text; it takes the color of the text round it. */
(function () {
  'use strict';
  var P = {
    home: '<path d="M4 11l8-7 8 7v9.5h-5.5V14h-5v6.5H4z"/>',
    apps: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>',
    photos: '<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M4 16l5-4.5 4 3.5 3-2.5 4.5 4"/><circle cx="15.5" cy="9.5" r="1.3"/>',
    film: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M8 5v14M16 5v14M3.5 10H8M3.5 14H8M16 10h4.5M16 14h4.5"/>',
    games: '<path d="M7.5 7h9a5 5 0 0 1 4.9 4l1 4.6a2.4 2.4 0 0 1-4.2 2L16 15H8l-2.2 2.6a2.4 2.4 0 0 1-4.2-2l1-4.6A5 5 0 0 1 7.5 7z"/><path d="M8 9.5v3M6.5 11h3M16 10h.01M17.5 12h.01"/>',
    input: '<rect x="3" y="5" width="18" height="12" rx="2"/><path d="M9 20.5h6M8 11h7M12.5 8.5L15 11l-2.5 2.5"/>',
    search: '<circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.5 15.5L21 21"/>',
    wifi: '<path d="M3 9.5a13 13 0 0 1 18 0M6 13a8.7 8.7 0 0 1 12 0M9 16.3a4.4 4.4 0 0 1 6 0"/><path d="M12 19.5h.01"/>',
    settings: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
    flame: '<path d="M12 2.5c1 3.5 5.5 5.5 5.5 10.8A5.5 5.5 0 0 1 12 21a5.5 5.5 0 0 1-5.5-7.2c.4-1.7 1.5-2.5 1.9-4 1 .6 1.6 1.4 1.8 2.5C12 10 12.6 6 12 2.5z" fill="currentColor" stroke="none"/>',
    play: '<path d="M8 5.5l11 6.5-11 6.5z" fill="currentColor"/>',
    pause: '<path d="M8 5.5v13M16 5.5v13"/>',
    next: '<path d="M6 6l8 6-8 6zM18 6v12" fill="currentColor"/>',
    prev: '<path d="M18 6l-8 6 8 6zM6 6v12" fill="currentColor"/>',
    desk: '<rect x="3" y="5" width="18" height="11" rx="2"/><path d="M9 20h6M12 16v4"/>',
    printer: '<path d="M5 4h14v16H5z"/><path d="M5 8h14M10 8v3h4V8M12 11v2M8 17h8"/>',
    truck: '<path d="M2.5 16V9h7l1-3h5l3 4h3v6z"/><circle cx="7" cy="17" r="2"/><circle cx="17" cy="17" r="2"/>',
    music: '<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3.6 6 3.6 9S15 18 12 21c-3-3-3.6-6-3.6-9S9 6 12 3z"/>',
    store: '<path d="M5 9h14l-1 11H6z"/><path d="M8.5 9V7a3.5 3.5 0 0 1 7 0v2"/>',
    user: '<circle cx="12" cy="8" r="4"/><path d="M4.5 20.5a7.5 7.5 0 0 1 15 0"/>',
    door: '<path d="M5 20V9l5-5h9v16zM5 12h14M15 15h2"/>',
    link: '<circle cx="6" cy="12" r="2.5"/><circle cx="18" cy="6" r="2.5"/><circle cx="18" cy="18" r="2.5"/><path d="M8.3 11l7.4-4M8.3 13l7.4 4"/>',
    bt: '<path d="M7 8l10 8-5 4V4l5 4L7 16"/>',
    moon: '<path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5z"/>',
    quiet: '<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5h4"/>',
    couch: '<path d="M5 11V8a2.5 2.5 0 0 1 2.5-2.5h9A2.5 2.5 0 0 1 19 8v3M3 12.5a2 2 0 0 1 4 0V14h10v-1.5a2 2 0 0 1 4 0V18H3zM6 18v2M18 18v2"/>',
    clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3.5 2"/>',
    contrast: '<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5v17a8.5 8.5 0 0 0 0-17z" fill="currentColor"/>',
    volume: '<path d="M4 10v4h3.5L12 18V6L7.5 10zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.5 1.5M16.9 16.9l1.5 1.5M18.4 5.6l-1.5 1.5M7.1 16.9l-1.5 1.5"/>',
    files: '<path d="M3 7.5A2.5 2.5 0 0 1 5.5 5h4l2.2 2.5h6.8A2.5 2.5 0 0 1 21 10v7a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17z"/>',
    helper: '<circle cx="12" cy="12" r="4"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1"/>',
    download: '<path d="M12 4v11M7.5 11l4.5 4.5 4.5-4.5M5 20h14"/>',
    doc: '<path d="M6 3.5h8.5L19 8v12.5H6zM14 3.5V8.5h5"/>',
    lock: '<rect x="5" y="11" width="14" height="9.5" rx="2.5"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/>',
    gear: '<circle cx="12" cy="12" r="3"/><path d="M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M6 6l2.1 2.1M15.9 15.9L18 18M18 6l-2.1 2.1M8.1 15.9L6 18"/><circle cx="12" cy="12" r="6"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
    warn: '<path d="M12 4l9 16H3zM12 10v4M12 17h.01"/>',
    temp: '<path d="M10 14V5.5a2 2 0 0 1 4 0V14a4 4 0 1 1-4 0zM12 9v8M17 6h2.5M17 9.5h2.5"/>',
    down: '<path d="M7 10l5 5 5-5"/>',
    right: '<path d="M10 7l5 5-5 5"/>',
    back: '<path d="M14 7l-5 5 5 5"/>',
    x: '<path d="M7 7l10 10M17 7L7 17"/>',
    power: '<path d="M12 3v8M6.5 6.5a8 8 0 1 0 11 0"/>',
    bell: '<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5h4"/>',
    camera: '<path d="M4 8V4h4M20 8V4h-4M4 16v4h4M20 16v4h-4"/><circle cx="12" cy="12" r="3.5"/>',
    notes: '<path d="M6 3.5h9L19 8v12.5H6z"/><path d="M9 11h7M9 15h5"/>',
    battery: '<rect x="2.5" y="8" width="16" height="8.5" rx="2.5"/><path d="M21 11v2.5"/><path d="M5 10.5h9v3.5H5z" fill="currentColor" stroke="none"/>',
    back2: '<path d="M9 7l-5 5 5 5M4 12h11a5 5 0 0 1 0 10h-3"/>',
    drive: '<rect x="3.5" y="7" width="17" height="10" rx="2.5"/><path d="M7 13.5h4M16.5 13.5h.01"/>',
    chat: '<path d="M4 5h16v11H10l-4.5 4v-4H4z"/>',
    pin: '<path d="M12 21c4-5 6.5-8 6.5-11a6.5 6.5 0 0 0-13 0c0 3 2.5 6 6.5 11z"/><circle cx="12" cy="10" r="2.3"/>',
    fuel: '<path d="M5 20V5.5A1.5 1.5 0 0 1 6.5 4h6A1.5 1.5 0 0 1 14 5.5V20M4 20h11M14 11h2v5.5a1.5 1.5 0 0 0 3 0V9l-3-3M7.5 7.5h4"/>'
  };
  /** An icon: its name, its size, and (when wanted) the line's width and a style. */
  window.hearthTVIcon = function (n, size, width, style) {
    return '<svg aria-hidden="true" width="' + (size || 32) + '" height="' + (size || 32) + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="' + (width || 1.7) + '" stroke-linecap="round" stroke-linejoin="round" style="flex:none;display:block;' + (style || '') + '">' + (P[n] || P.info) + '</svg>';
  };
  window.hearthTVIcon.names = Object.keys(P);
})();
