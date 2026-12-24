/* Settings (docs/mockups/hearth-tv-match-hearth, TVArcade3 and TVGlass3): the PC's section names down the side, Find a
   setting, and every setting the TV has in one of them (rules.js SECTIONS and PAGES say which; test/settings.test.js keeps
   the list of the ones it had before). T.settingsIndex() is every row, for search. */
(function () {
  'use strict';
  var T = window.hearthTV, E = T.esc;
  var R = window.HearthTVRules;
  var ST = { page: '', sub: '', find: '', clean: null, adb: null, checking: false, ctrls: null };
  var WATCH = ['Watch for things turning back on', 'Checks each time the TV starts and after updates'];

  // ---------- Typing a name or a password with the remote ----------
  T.askText = function (title, initial, done, opts) {
    opts = opts || {};
    var text = initial || '', caps = false, sym = false;
    T.open({
      id: 'text', first: 'tk' + (opts.digits ? '1' : 'a'),
      render: function () {
        var h = '<div class="dim"><div class="dialog on-panel" style="width:1100px"><span style="font-size:30px;font-weight:700">' + E(title) + '</span>' +
          '<div style="height:72px;border-radius:var(--r);background:var(--bg);border:2px solid var(--focus);display:flex;align-items:center;padding:0 20px;font-size:30px;font-weight:600">' + E(opts.secret ? text.replace(/./g, '●') : text) + '<span style="display:inline-block;width:3px;height:32px;background:var(--focus);margin-left:2px"></span></div>' +
          '<div style="display:grid;grid-template-columns:repeat(13,minmax(0,1fr));gap:8px">';
        var chars = opts.digits ? '1234567890' : sym ? '!#$%^&*()+=?,;\'"~`[]{}<>|\\1234567890-_.@:/ ' : 'abcdefghijklmnopqrstuvwxyz1234567890-_.@:/ ';
        chars.split('').forEach(function (c) { var s = caps ? c.toUpperCase() : c; h += '<button class="key" data-f data-key="tk' + (c === ' ' ? 'sp' : sym ? 's' + chars.indexOf(c) : c) + '" data-act="c" data-arg="' + E(s) + '">' + (c === ' ' ? '␣' : E(s)) + '</button>'; });
        h += '</div><div style="display:flex;gap:12px">' + (opts.digits ? '' : (sym ? '' : '<button class="btn small" data-f data-key="tkCaps" data-act="caps">' + (caps ? 'abc' : 'ABC') + '</button>') + '<button class="btn small" data-f data-key="tkSym" data-act="sym">' + (sym ? 'abc' : '#+=') + '</button>') +
          '<button class="btn small" data-f data-key="tkDel" data-act="del">⌫ Delete</button><div style="flex:1"></div><button class="btn small" data-f data-key="tkCancel" data-act="close">Cancel</button><button class="btn small primary" data-f data-key="tkOk" data-act="ok">' + E(opts.ok || 'Done') + '</button></div></div></div>';
        return h;
      },
      key: function (k, e) { if (e && k.length === 1) { text += k; T.renderLayer(); return true; } if (e && k === 'Backspace') { text = text.slice(0, -1); T.renderLayer(); return true; } return false; },
      act: function (act, arg) {
        if (act === 'c') text += arg; else if (act === 'del') text = text.slice(0, -1); else if (act === 'caps') caps = !caps; else if (act === 'sym') sym = !sym;
        else if (act === 'ok') { T.close(); done(text); return true; } else return false;
        T.renderLayer(); return true;
      }
    });
  };
  /** A list to pick from (a look, a sub-theme, a wallpaper...). */
  T.pickFrom = function (title, items, cur, done) {
    T.open({
      id: 'pick', first: 'pi' + Math.max(0, items.findIndex(function (x) { return x.id === cur; })),
      render: function () {
        var h = '<div class="dim"><div class="dialog on-panel" style="width:1000px;max-height:900px"><span style="font-size:30px;font-weight:700">' + E(title) + '</span><div data-scrolly style="display:grid;grid-template-columns:repeat(' + (items.some(function (x) { return x.img; }) ? 3 : 2) + ',minmax(0,1fr));gap:12px;overflow:hidden;padding:8px;margin:-8px">';
        items.forEach(function (x, i) {
          h += '<button data-f data-key="pi' + i + '" data-act="p" data-arg="' + i + '" style="display:flex;flex-direction:column;gap:6px;padding:16px;border-radius:var(--r);background:' + (x.id === cur ? 'var(--panel3)' : 'var(--panel2)') + ';text-align:left">' +
            (x.img ? '<span style="height:120px;border-radius:var(--r);position:relative;overflow:hidden;display:block;background:var(--bg)"><img class="art" src="' + E(x.img) + '" alt="" loading="lazy"></span>' : '') +
            (x.swatch ? '<span style="display:flex;gap:6px">' + x.swatch.map(function (c) { return '<span style="width:28px;height:28px;border-radius:14px;background:' + E(c) + '"></span>'; }).join('') + '</span>' : '') +
            '<span style="font-size:20px;font-weight:700">' + E(x.label) + (x.id === cur ? ' ✓' : '') + '</span>' + (x.desc ? '<span class="muted" style="font-size:16px">' + E(x.desc) + '</span>' : '') + '</button>';
        });
        return h + '</div><div style="display:flex;justify-content:flex-end"><button class="btn small" data-f data-key="piBack" data-act="close">↩ Back</button></div></div></div>';
      },
      act: function (act, arg) { if (act === 'p') { T.close(); done(items[Number(arg)]); return true; } return false; }
    });
  };

  // ---------- Rows ----------
  // Every row has a name, words under it, an icon and one control: a switch, a drop-down, a button, or just what it says.
  var ROWS = [];
  function row(kind, name, why, more) { ROWS.push(Object.assign({ kind: kind, name: name, why: why }, more)); }
  function head(n) { ROWS.push({ kind: 'head', name: n }); }
  function note(t) { ROWS.push({ kind: 'note', name: t }); }
  function toggle(name, why, icon, on, fn, opts) { row('toggle', name, why, Object.assign({ icon: icon, on: !!on, fn: fn }, opts || {})); }
  /** A drop-down: opts is [[value, words, about], ...]. */
  function drop(name, why, icon, val, list, fn, opts) {
    var cur = list.filter(function (o) { return o[0] === val; })[0];
    row('drop', name, why, Object.assign({ icon: icon, val: cur ? cur[1] : 'Pick', fn: function () { T.pickFrom(name, list.map(function (o) { return { id: o[0], label: o[1], desc: o[2] || '' }; }), val, function (x) { if (fn(x.id) === false) return; T.toast(name + ': ' + x.label + ' · saved'); T.render(); }); } }, opts || {}));
  }
  function pick(name, why, icon, path, list, after) {
    var p = path.split('.'), cur = p.length > 1 ? T.settings[p[0]][p[1]] : T.settings[path];
    drop(name, why, icon, cur, list, function (v) { T.set(path, v); if (after) after(v); });
  }
  function button(name, why, icon, val, fn, opts) { row('button', name, why, Object.assign({ icon: icon, val: val, fn: fn }, opts || {})); }
  function says(name, why, icon, val, opts) { row('says', name, why, Object.assign({ icon: icon, val: val }, opts || {})); }
  function system(which, sorry) { return function () { if (!T.n('openSystem', which)) T.toast(sorry || 'The TV\'s settings couldn\'t be opened'); }; }
  function page(name) { return function () { open(name); }; }
  function tvSwitch(key, v) { T.call('tvSetting', key, v ? '1' : '0').then(function (r) { if (!r || !r.adb) T.toast('Saved. The TV\'s own switch needs network debugging (Settings › TV Cleanup)'); }); }

  var AFTER = { 5: '5 minutes', 10: '10 minutes', 30: '30 minutes', 0: 'Never' };
  var PICS = { media: 'My Media', wallpapers: 'Hearth wallpapers', space: 'Space photos' };
  var TEXT = [['s', 'Medium'], ['m', 'Large'], ['l', 'Extra large']];
  function textSize() { pick('Text size', 'For the couch', 'keyboard', 'textSize', TEXT, T.applyComfort); }

  var BUILD = {
    'System': function (s) {
      head('Picture and sound in Hearth TV\'s player');
      toggle('Match the video\'s frame rate', 'Smoother movies on this TV', 'film', s.player.frame, function (v) { T.set('player.frame', v); });
      pick('HDR', 'Automatic uses it when the video has it', 'sun', 'player.hdr', [['auto', 'Automatic'], ['off', 'Always off']]);
      toggle('Night mode', 'Quieter loud scenes', 'moon', s.player.night, function (v) { T.set('player.night', v); });
      drop('Sound comes out of', 'The TV switches to it', 'volume', s.player.out === 'arc' ? 'arc' : 'tv', [['tv', 'TV speakers'], ['arc', 'Soundbar (HDMI ARC)']], function (v) {
        T.set('player.out', v);
        T.call('tvSetting', 'hdmi_system_audio_control', v === 'arc' ? '1' : '0').then(function (r) { if (!r || !r.adb) T.toast('Saved. Switching the TV\'s sound needs network debugging (Settings › TV Cleanup)'); });
      });
      head('Evening');
      pick('Night light', 'Warmer colors on Hearth TV\'s own pages and videos', 'moon', 'nightLight.mode', [['off', 'Off'], ['auto', 'From 9 PM to 6 AM'], ['on', 'On']], T.applyComfort);
      button('Sleep timer', 'Turns the TV off after a while', 'clock', T.n('sleepLeft') ? T.n('sleepLeft') + ' min left' : 'Off', function () { T.sleepPick(); });
      head('The TV itself');
      button('TCL picture and sound settings', 'Brightness, picture mode, motion: these stay in the TV\'s own menu', 'desk', 'Open', system('picture'));
      var dev = T.json('device') || {};
      says('Model', 'From the TV\'s Settings › System › About', 'info', ((dev.maker || '') + ' ' + (dev.model || '')).trim() || 'Not said');
      says('Android TV OS build', 'Android ' + (dev.android || ''), 'info', dev.build || 'Not said');
      note('Hearth TV never changes the TV\'s own picture settings.');
    },
    'Bluetooth & devices': function () {
      var cs = ST.ctrls || T.json('controllers') || [], on = !T.N || T.n('bluetoothOn');
      says('Bluetooth', on ? 'Remotes, controllers and headphones can connect' : 'Turn it on in the TV\'s own settings', 'bt', on ? 'On' : 'Off', { good: on });
      head('Connected');
      if (!cs.length) note('Nothing connected besides the TV\'s own buttons.');
      cs.forEach(function (c) { says(c.name, c.pad ? 'Controller' : 'Remote', c.pad ? 'games' : 'couch', 'Connected', { good: true }); });
      button('Add a controller', 'Hold the pair button on the controller', 'bt', 'Add', system('bluetooth'));
    },
    'Network & internet': function (s) {
      var n = T.json('net'), w = R.netWords(n);
      if (n && n.way === 'wifi' && !n.name && T.quick.wifi) w.sub = T.quick.wifi;
      says(n && n.way === 'cable' ? 'Network cable' : 'Wi-Fi', !n ? 'This TV didn\'t say how it\'s connected' : n.works ? 'Connected to the internet' : 'No internet right now', 'wifi', w.sub, { good: w.on, bad: n && !w.on });
      button('The TV\'s network settings', 'Pick a Wi-Fi network or type its password', 'settings', 'Open', system('network'));
      if (T.n('tailscaleInstalled')) toggle('Turn on Tailscale when Hearth TV starts', 'So your PC is reachable after the TV restarts (TCL\'s TVs don\'t let Tailscale start by itself)', 'link', s.media.tailscale !== false, function (v) { T.set('media.tailscale', v); if (v) T.n('tailscaleConnect'); });
    },
    'Personalization': function (s) {
      var f = T.data.follow || T.readPc(), pcs = R.pcs(T.data.link && T.data.link.peers), pc = T.pcLook, why = f.problem, on = s.followPc !== false;
      toggle('Follow my PC', !on ? 'Look, colors and wallpaper picked here' : pc && !why ? 'Look, colors and wallpaper from ' + pc.pc : pc ? 'As ' + pc.pc + ' was last seen. ' + why : !pcs.length ? 'Pair a PC first (Your devices); picked here until then' : (why || 'Asking your PC') + '; picked here until then', 'link', on, function (v) {
        T.set('followPc', v); T.said = ''; T.applyLook(); if (v) again();
      });
      if (T.said) note(T.said);
      row('looks', 'Look', 'Arcade, Glass or Solid', { more: 'theme' });
      row('accents', 'Accent', 'On the bar, buttons and every page', { icon: 'contrast', more: 'color colour ' + R.ACCENTS.map(function (a) { return a[0]; }).join(' ') });
      button('Home page', 'What\'s on it and in which order', 'home', 'Edit', page('Home page'), { down: true });
      textSize();
      button('Screensaver', (Number(s.saver.after) ? 'After ' + AFTER[s.saver.after] : 'Only when you start it') + ', ' + ({ media: 'your pictures', wallpapers: 'Hearth\'s pictures', space: 'pictures of space' }[s.saver.pictures] || ''), 'moon', PICS[s.saver.pictures] || 'My Media', page('Screensaver'), { down: true });
      head('More');
      if (on && pcs.length > 1) drop('Which PC', 'The one whose look comes here', 'desk', s.followPcId, [['', 'The first one on']].concat(pcs.map(function (p) { return [p.id, p.name, p.online ? 'On' : 'Off or asleep']; })), function (v) { T.set('followPcId', v); again(); });
      button('Wallpaper', 'Behind every page', 'photos', wallName(), wallPick, { more: 'background behind home', down: true });
      drop('Dark or light', 'Every page', 'contrast', T.settingsLook && T.settingsLook.mode === 'light' ? 'light' : 'dark', [['dark', 'Dark'], ['light', 'Light']], function (v) { T.pickOwn({ mode: v }, v === 'dark' ? 'Dark' : 'Light'); return false; });
      button('Every Hearth OS look', 'Steam-style, Gaming, Cabin and the others, with their sub-themes', 'apps', s.hearthLook === 'own' ? T.lookName() : 'See them', page('Hearth OS looks'), { more: 'palette themes gold' });
      if (s.styleBefore) button('Go back to how it was', 'The look, accent and background from before Hearth\'s look', 'back2', 'Go back', function () { T.said = ''; T.backToBefore(); });
    },
    'Hearth OS looks': function (s) {
      var own = s.hearthLook === 'own', look = T.palettes && T.palettes[s.look], subs = (look && look.subThemes || []).concat((T.palettes && T.palettes.blackSet) || []);
      note(own ? 'One of these is on now.' : 'Pick one to use it in place of ' + T.lookName() + '. Arcade, Glass and Solid stay on the page before.');
      button('Hearth OS look', 'Every look, as on the PC', 'contrast', own && look ? look.label : 'Pick', function () {
        T.pickFrom('Every Hearth OS look', T.looks().map(function (l) { var c = T.palettes[l.id].dark || {}; return { id: l.id, label: l.label, desc: l.desc, swatch: [c.bg, c.panel3 || c.panel2, c.ember, c.flame] }; }), own ? s.look : '', function (x) { T.pickOwn({ hearthLook: 'own', look: x.id, sub: '', accent: '' }, 'Look: ' + x.label); });
      }, { down: true });
      button('Sub-theme', 'A variation of the look: its own colors and wallpaper', 'contrast', own ? (subs.filter(function (x) { return x.id === s.sub; })[0] || { label: 'The look\'s own' }).label : 'For a Hearth OS look', !own ? null : function () {
        T.pickFrom('Sub-theme', [{ id: '', label: 'The look\'s own', desc: '' }].concat(subs.map(function (x) { var c = x.dark || {}; return { id: x.id, label: x.label, desc: x.desc || '', swatch: [c.bg, c.panel3 || c.panel2, c.ember, c.flame].filter(Boolean) }; })), s.sub, function (x) { T.pickOwn({ sub: x.id }, 'Sub-theme: ' + x.label); });
      }, { down: true });
      var acc = (T.palettes && T.palettes.accents) || [], cur = (T.settingsLook || {}).accent || '';
      button('More accents', 'Hearth OS\'s own eight, or the look\'s own', 'contrast', (acc.filter(function (a) { return a.color.toLowerCase() === cur.toLowerCase(); })[0] || { name: cur ? 'Another' : 'The look\'s own' }).name, function () {
        T.pickFrom('Accent', [{ id: '', label: 'The look\'s own' }].concat(acc.map(function (a) { return { id: a.color, label: a.name, swatch: [a.color] }; })), cur, function (x) { T.pickOwn({ accent: x.id }, 'Accent: ' + x.label); });
      }, { down: true });
    },
    'Home page': function (s) {
      toggle('Featured banner', 'The big picture at the top', 'photos', s.home.hero, function (v) { T.set('home.hero', v); });
      pick('Featured banner changes every', 'Stops while you are on it', 'clock', 'home.rotate', [[7, '7 seconds'], [15, '15 seconds'], [0, 'Never']]);
      toggle('Keep watching row', 'Your PC and Theater', 'play', s.home.rowKeep, function (v) { T.set('home.rowKeep', v); });
      toggle('Your apps row', 'Further down the page', 'apps', s.home.rowApps, function (v) { T.set('home.rowApps', v); });
      button('Which apps, and their order', 'Add, remove, move left or right', 'apps', 'Open', function () { T.go('apps'); });
      toggle('Recently added on your PC', 'New shows, movies and music', 'download', s.home.rowNew, function (v) { T.set('home.rowNew', v); });
      toggle('Theater row', 'Your saved links', 'film', s.home.rowTheater, function (v) { T.set('home.rowTheater', v); });
      note('Changes show up on Home right away.');
    },
    'Screensaver': function (s) {
      pick('Start after', 'Only when nothing is playing', 'clock', 'saver.after', [5, 10, 30, 0].map(function (m) { return [m, AFTER[m]]; }), function () { T.idle(); });
      pick('Pictures', 'Stills from your shows and movies, your Hearth wallpapers, or space photos', 'photos', 'saver.pictures', ['media', 'wallpapers', 'space'].map(function (p) { return [p, PICS[p]]; }));
      toggle('Show the clock', 'And the date, in a corner', 'clock', s.saver.clock, function (v) { T.set('saver.clock', v); });
      button('Preview the screensaver', 'Any button ends it', 'moon', 'Preview', function () { T.go('screensaver'); });
      button('Use it as the TV\'s own screensaver', 'The TV\'s Settings › Screensaver: pick Hearth TV', 'desk', 'Open', system('screensaver'));
    },
    'Apps': function () {
      var n = (T.json('apps') || []).length;
      button('Every app on this TV', n + ' installed. Open, put on Home, move, clear an app\'s cache', 'apps', 'Open', function () { T.go('apps'); });
      button('The TV\'s app settings', 'Uninstall an app or change what it\'s allowed to do', 'settings', 'Open', system('apps'));
      if (T.N) { var ok = T.n('noticeAccess'); toggleless('Other apps\' notifications and music', 'In quick settings: only shown there, never kept or sent anywhere', 'bell', ok); }
      button('Apps the TV came with', 'TV Cleanup switches off the ones that show ads or watch what you watch', 'x', 'TV Cleanup', page('TV Cleanup'));
    },
    'Accounts': function (s) {
      head('Who uses this TV');
      T.profiles().forEach(function (p, i) {
        button(p.name, (i === 0 ? 'Owner, can change settings' : p.kids ? 'Kids, only shows rated for kids' : 'Own Keep watching and pinned shows') + (T.currentProfile().id === p.id ? ', watching now' : ''), 'user', 'Edit', function () { editProfile(p); }, { swatch: p.color && p.color[0] === '#' ? p.color : T.PROFILE_COLORS[i % 6], more: 'profile' });
      });
      button('Add a profile', 'Its own Keep watching, pins and apps', 'user', 'Add', function () {
        T.askText('Name for the new profile', '', function (n) {
          if (!n.trim()) return;
          var ps = T.profiles().slice(); ps.push({ id: 'p' + Date.now().toString(36), name: n.trim(), color: T.PROFILE_COLORS[ps.length % 6], kids: false }); T.set('profiles', ps); T.toast('Added ' + n.trim()); T.render();
        });
      });
      head('Safety');
      toggle('Kids profile', 'This profile only: shows rated for kids; no Settings, no app installs', 'user', T.currentProfile().kids, function (v) {
        var cur = T.currentProfile(); if (T.profiles()[0].id === cur.id && v) { T.toast('The owner profile can\'t be a kids profile'); return false; }
        T.set('profiles', T.profiles().map(function (p) { return p.id === cur.id ? Object.assign({}, p, { kids: v }) : p; }));
      });
      toggle('PIN for Settings', 'Asks for a 4-digit PIN before anything here changes, and to leave a kids profile', 'lock', s.pinOn && s.pin, function (v) {
        if (v) { T.askPin(function (pin) { T.set('pin', pin); T.set('pinOn', true); T._pinOk = true; T.toast('PIN set'); T.render(); }, true); return false; }
        T.set('pinOn', false);
      });
    },
    'Accessibility': function (s) {
      textSize();
      toggle('Less movement', 'Nothing slides or grows, and the banner stays still', 'helper', s.reduceMotion, function (v) { T.set('reduceMotion', v); T.applyComfort(); }, { more: 'reduce motion animation' });
      toggle('Clearer voices', 'Lifts speech above music and effects', 'volume', s.player.dialog, function (v) { T.set('player.dialog', v); });
      pick('Subtitle size', 'In Hearth TV\'s player', 'doc', 'player.subSize', [['s', 'Small'], ['m', 'Medium'], ['l', 'Large']]);
      if (T.N) { var on = T.n('homeButtonOn'); button('Home button helper', on ? 'The remote\'s Home button opens Hearth TV, and the sleep timer can turn the TV off' : 'Off: turn on "Hearth TV: Home button" in the TV\'s Accessibility settings', 'home', on ? 'On' : 'Turn on', system('accessibility'), { good: on }); }
    },
    'Updates': function (s) {
      var u = T.quick.update;
      says('Version', 'You pick the version number for each release', 'info', 'Hearth TV ' + (T.n('version') || '1.0'));
      button('Check for updates', ST.asking ? 'Asking GitHub…' : u ? (u.error ? u.error : u.newer ? 'Hearth TV ' + u.latest + ' is ready' : 'You have the newest Hearth TV') : 'Hearth TV updates itself from inside the app', 'download', ST.asking ? 'Checking…' : u && u.newer ? 'Install' : u && u.error ? 'Try again' : u ? 'Up to date' : 'Check', function () {
        if (u && u.newer) { T.installUpdate(); return; }
        ST.asking = true; T.quick.checkUpdate().then(function () { ST.asking = false; redraw(); });
      }, { good: u && !u.newer && !u.error, update: true });
      toggle('Install updates by themselves', 'While nothing is playing and Home is showing. Off: asks first', 'download', s.updates.auto, function (v) { T.set('updates.auto', v); });
    },
    'TV, inputs & remote': function (s) {
      var st = ST.clean || {}, dirty = GROUPS.filter(function (g) { return g.bad && st[g.id] && st[g.id].present && st[g.id].on; }).length;
      button('TV Cleanup', 'Ads, sponsored rows and screen tracking, switched off', 'x', dirty ? dirty + (dirty === 1 ? ' thing on' : ' things on') : 'Your TV is clean', page('TV Cleanup'), { good: !dirty, bad: !!dirty });
      var ins = T.json('inputs') || [];
      head('Inputs');
      if (!ins.length) note('This TV didn\'t list any inputs to Hearth TV.');
      ins.forEach(function (x) {
        if (x.kind === 'tuner') return;
        var cur = (s.inputs.names || {})[x.id] || x.custom || x.label;
        var setName = function (n) { var all = Object.assign({}, s.inputs.names || {}); all[x.id] = n; T.set('inputs.names', all); T.toast(x.label + ' is now "' + n + '"'); T.render(); };
        button(x.label, (x.state === 'signal' ? 'Signal' : x.state === 'standby' ? 'Standby' : 'No signal') + ', pick a name for it', 'input', cur, function () {
          var names = [x.custom || x.label, 'Nvidia PC', 'Game console', 'Cable box', 'Blu-ray player', 'Soundbar']; if (names.indexOf(cur) < 0) names.push(cur);
          T.pickFrom('A name for ' + x.label, names.map(function (n) { return { id: n, label: n }; }).concat([{ id: '', label: 'Type a name…' }]), cur, function (y) { if (y.id) setName(y.id); else T.askText('A name for ' + x.label, '', function (t) { if (t.trim()) setName(t.trim()); }); });
        }, { down: true, more: 'input name' });
      });
      ins.forEach(function (x) {
        if (x.kind === 'tuner') return;
        toggle('Hide ' + ((s.inputs.names || {})[x.id] || x.label) + ' from the input list', x.kind === 'av' ? 'Rarely used' : 'It stays plugged in and working', 'input', (s.inputs.hidden || {})[x.id], function (v) { var all = Object.assign({}, s.inputs.hidden || {}); all[x.id] = v; T.set('inputs.hidden', all); });
      });
      if (ins.some(function (x) { return x.kind === 'tuner'; })) button('Live TV (antenna)', 'Opens the TV\'s Live TV app', 'desk', 'Scan again', function () { if (T.n('liveTv') === false) T.toast('The TV\'s Live TV app couldn\'t be opened'); });
      head('Switching');
      toggle('Inputs button on Home', 'On Hearth\'s bar; also the remote\'s Input button', 'input', s.inputs.button, function (v) { T.set('inputs.button', v); });
      toggle('Switch by itself when a device turns on', 'Uses HDMI-CEC: turn on the console or PC and the TV follows', 'input', s.inputs.autoSwitch, function (v) { T.set('inputs.autoSwitch', v); tvSwitch('hdmi_control_enabled', v); });
      toggle('Come back to Hearth TV when that device turns off', 'From its input, back to Home', 'home', s.inputs.backHome, function (v) { T.set('inputs.backHome', v); });
      drop('When the TV turns on, start on', 'Hearth TV\'s Home, or what you were on', 'power', s.inputs.startOn === 'last' ? 'last' : 'hearth', [['hearth', 'Hearth TV'], ['last', 'The last input used']], function (v) { T.set('inputs.startOn', v); });
      head('The remote');
      button('Button guide', 'What each button does in Hearth TV', 'couch', 'View', buttonGuide);
      toggle('Turn on with the TV', 'The TV remote also works devices plugged in over HDMI', 'power', T.n('tvSettingGet', 'hdmi_control_auto_wakeup_enabled') !== '0', function (v) {
        T.call('tvSetting', 'hdmi_control_auto_wakeup_enabled', v ? '1' : '0').then(function (r) { T.toast(!r || !r.adb ? 'This needs network debugging (Settings › TV Cleanup)' : 'Saved'); T.render(); });
      });
      note('Picture settings for each input stay in the TV\'s own menu. The pointer on websites is in Theater.');
    },
    'My Media': function (s) {
      var M = T.Media, sess = M.session(), libs = s.media.libraries || {};
      head('Your library');
      button(sess ? (sess.name || 'Nvidia PC') : 'Not connected', sess ? (sess.app === 'plex' ? 'Plex' : 'Jellyfin (Hearth Server)') + (sess.user ? ', signed in as ' + sess.user : '') + ', ' + sess.server.replace(/^https?:\/\//, '') : 'Sign in to see your PC\'s shows, movies and music', 'desk', sess ? 'Connected' : 'Connect', function () { mediaSignIn(); }, { good: !!sess, more: 'sign in jellyfin plex library' });
      drop('Library app on the PC', 'Hearth TV reads it directly; no app needed on the TV', 'photos', s.media.app === 'plex' ? 'plex' : 'jellyfin', [['jellyfin', 'Jellyfin'], ['plex', 'Plex']], function (v) { if (v === s.media.app) return; T.set('media.app', v); T.render(); T.toast('Now sign in to ' + (v === 'plex' ? 'Plex' : 'Jellyfin')); return false; });
      ['Shows', 'Movies', 'Music'].forEach(function (k) { toggle(k, 'Show this kind of item in My Media', { Shows: 'film', Movies: 'film', Music: 'music' }[k], libs[k] !== false, function (v) { var all = Object.assign({}, libs); all[k] = v; T.set('media.libraries', all); }); });
      head('Playing');
      pick('Quality', 'Original plays the file as it is when the network allows', 'film', 'media.quality', [['original', 'Original (best)'], ['1080p', '1080p'], ['720p', '720p']]);
      toggle('Lower quality when Wi-Fi is weak', 'When a video keeps stopping to load, the PC sends a smaller one', 'wifi', s.media.autoQuality, function (v) { T.set('media.autoQuality', v); });
      pick('Subtitles by default', 'Each show remembers its own choice after that', 'doc', 'media.subs', [['off', 'Off'], ['english', 'English'], ['spanish', 'Spanish']]);
      toggle('Wake the PC when needed', T.state.pcMac ? 'Turns the PC on over the network when you press Play' : 'Turns the PC on over the network (Hearth TV learns the PC\'s address the first time it\'s on)', 'power', s.media.wake, function (v) { T.set('media.wake', v); if (v) learnMac(); });
      if (sess) button('Sign out', 'This TV forgets the sign-in; your library stays on the PC', 'door', 'Sign out', function () { T.Media.signOut(); T.toast('Signed out of My Media'); T.render(); });
      note('Nothing is copied to the TV: shows stream from your PC.');
    },
    'Theater': function (s) {
      var n = (T.json('theater') || []).length;
      button('Your saved links', n ? n + (n === 1 ? ' link' : ' links') + ', played full screen' : 'None yet: add one from your phone, a Hearth PC or here', 'film', 'Open Theater', function () { T.go('theater'); }, { more: 'add a link' });
      says('Ads and pop-ups on websites', 'Blocked on every website opened from Theater', 'x', 'Blocked', { good: true });
      // The remote's mouse pointer on websites in Theater (pointer.js, ViewerActivity.kt).
      head('Pointer on websites');
      toggle('Start websites in pointer mode', 'The remote moves a mouse pointer on websites. Hold ↩ to switch to page mode', 'couch', s.pointer.startOn !== false, function (v) { T.set('pointer.startOn', v); });
      pick('Pointer speed', 'It starts slow and speeds up the longer you hold a button', 'couch', 'pointer.speed', [['slow', 'Slow'], ['normal', 'Normal'], ['fast', 'Fast']]);
      var size = { s: 'Small', m: 'Medium', l: 'Large' };
      drop('Pointer size', 'In your look\'s color, with a shadow so it shows on any page', 'couch', s.pointer.size, ['s', 'm', 'l'].map(function (k) { return [k, size[k]]; }), function (v) { T.set('pointer.size', v); }, { pointer: s.pointer.size });
    },
    'Your devices': function (s) {
      if (!T.n('linkAvailable')) { note('Hearth Link isn\'t in this build of Hearth TV. It needs Android 9 or newer.'); }
      else {
        var d = T.data.link || {}, me = d.me || {}, name = me.name || d.name || 'Living room TV';
        head('This TV');
        button('Name', 'How it shows on your other devices', 'desk', name, function () {
          T.askText('Name for this TV', name, function (n) { if (!n.trim()) return; T.call('link', 'settings.set', JSON.stringify({ name: n.trim() })).then(function () { T.toast('This TV is now "' + n.trim() + '"'); refreshLink(); }); });
        });
        toggle('Allow "Send to TV"', 'Links and videos sent from your devices open here', 'link', s.link.sendTo, function (v) { T.set('link.sendTo', v); });
        toggle('Quiet', 'What\'s sent waits in Notifications instead of coming up', 'quiet', s.quiet, function (v) { T.set('quiet', v); });
        head('Your devices');
        var peers = (d.peers || []).filter(function (p) { return !p.friend; });
        if (!peers.length) note(d.peers ? 'No devices paired yet.' : 'Hearth Link is starting…');
        peers.forEach(function (p) { button(p.name, p.lan && p.online ? 'On this network' : p.online ? 'Over the internet' : 'Last seen ' + ago(p.lastSeen), { handheld: 'games', truck: 'truck', tv: 'couch' }[p.kind] || 'desk', p.online ? 'Online' : 'Offline', function () { deviceMenu(p); }, { good: p.online }); });
        button('Pair a device', 'Your own device, or a friend\'s (kept separate)', 'link', 'Pair', pairDialog);
        // Hearth Link only lets your own devices send to a TV (hosts/hearth-link/src/tv.rs), so this can't be turned on.
        row('cant', 'Friends can send to this TV', 'Not possible yet: Hearth Link only lets your own devices send', { icon: 'user', val: 'Off' });
        var friends = (d.peers || []).filter(function (p) { return p.friend; });
        if (friends.length) { head('Friends\' devices'); friends.forEach(function (p) { button(p.name, 'A friend\'s device', 'user', p.online ? 'Online' : 'Offline', function () { deviceMenu(p); }); }); }
        note('A device paired as "my device" joins all your devices; a friend\'s device stays separate.');
      }
    },
    'Help & logs': function () {
      button('What the buttons do', 'The remote, a controller, and the pointer on websites', 'couch', 'View', buttonGuide);
      button('Set up again', 'Your PC, your apps and TV Cleanup, one step at a time. Nothing is erased', 'home', 'Start', function () { T.go('setup', 'again'); });
      button('What Hearth TV noted', 'Its own log, for when something goes wrong', 'doc', 'View', showLog);
      head('Pictures');
      says('Shows\', movies\' and music pictures', 'From your library (Jellyfin or Plex on your PC)', 'photos', '');
      says('Looks and wallpapers', 'Hearth OS\'s own (Settings › Personalization)', 'photos', '');
    }
  };
  function toggleless(name, why, icon, ok) {
    button(name, why, icon, ok ? 'Allowed' : 'Allow', function () { if (ok) T.toast('It\'s allowed. Android\'s own settings can take it back'); else T.quick.act('qallow'); }, { good: ok });
  }
  function again() { T.call('pcLookAgain').then(function () { T.readPc(); T.applyLook(); redraw(); }); }
  function redraw() { if (T.cur === 'settings' && !T.layer) T.render(); }
  function pageRows(name) { ROWS = []; (BUILD[name] || function () {})(T.settings); return ROWS; }
  /** Every setting, for search: its name, where it is, and the key that focuses it. Made from the same rows the pages show. */
  T.settingsIndex = function () {
    if (ST.index && Date.now() - ST.indexAt < 5000) return ST.index;
    var out = [], add = function (r, sec, pg) { if (r.kind !== 'head' && r.kind !== 'note' && r.name) out.push({ name: r.name, sec: sec, page: pg, icon: r.icon, key: keyOf(r), more: [r.why, r.more, typeof r.val === 'string' ? r.val : ''].filter(Boolean).join(' ') }); };
    if (!ST.clean) ST.clean = T.json('cleanupStatus');
    R.SECTIONS.forEach(function (s) {
      out.push({ name: s.id, sec: s.id, page: '', icon: s.icon, key: 'n' + s.id, more: s.about });
      pageRows(s.id).forEach(function (r) { add(r, s.id, ''); });
      Object.keys(R.PAGES).filter(function (p) { return R.PAGES[p] === s.id; }).forEach(function (p) {
        if (p === 'TV Cleanup') GROUPS.concat([{ id: 'watch', name: WATCH[0], why: WATCH[1] }]).forEach(function (g) { out.push({ name: g.name, sec: s.id, page: p, icon: 'x', key: 'cg' + g.id, more: g.why }); });
        else pageRows(p).forEach(function (r) { add(r, s.id, p); });
      });
    });
    ST.index = out; ST.indexAt = Date.now(); return out;
  };
  function keyOf(r) { return r.kind === 'looks' ? 'look-arcade' : r.kind === 'accents' ? 'ac0' : 's-' + R.slug(r.name); }
  function wallPick() {
    var s = T.settings, f = T.data.follow || {}, own = lookWall();
    var items = [{ id: 'look', label: 'The look\'s own', img: own }];
    if (s.followPc !== false && T.pcLook) items.unshift({ id: 'pc', label: 'From my PC', img: T.pcLook.wallpaper || own, desc: T.pcLook.wallpaper ? '' : 'Your PC uses its look\'s own' });
    T.pickFrom('Wallpaper', items.concat(WALLS.map(function (w) { return { id: w, label: nice(w), img: T.wallpaperUrl(w) }; })), s.wallpaper || (s.followPc !== false && T.pcLook ? 'pc' : 'look'), function (x) { T.set('wallpaper', x.id); T.applyLook(); T.toast('Wallpaper: ' + x.label + ' · saved'); T.render(); });
  }
  function showLog() {
    var lines = String(T.n('logs') || '').trim().split('\n').slice(-60).reverse();
    T.open({ id: 'log', first: 'lgClose',
      render: function () { return '<div class="dim"><div class="dialog on-panel" style="width:1500px;height:900px"><span style="font-size:32px;font-weight:700">What Hearth TV noted</span><span class="muted" style="font-size:20px">The newest first. It stays on this TV.</span><div data-lg style="flex:1;min-height:0;overflow:hidden;scroll-behavior:auto;font-size:18px;line-height:1.5;white-space:pre-wrap;overflow-wrap:anywhere">' + (E(lines.join('\n')) || 'Nothing yet') + '</div><div style="display:flex;gap:14px;justify-content:flex-end;align-items:center"><span class="muted" style="font-size:19px;margin-right:auto">▲▼ scroll</span><button class="btn small primary" data-f data-key="lgClose" data-act="close">Close</button></div></div></div>'; },
      key: function (k) { var d = k === 'ArrowDown' ? 1 : k === 'ArrowUp' ? -1 : 0, e = document.querySelector('[data-lg]'); if (!d || !e) return false; e.scrollTop += d * 160; return true; } });
  }
  var WALLS = ['builtin:slate-horizon', 'builtin:slate-dusk', 'builtin:slate-ridges', 'builtin:slate-nebula', 'builtin:slate-facets', 'builtin:slate-contours',
    'tv:theme/backgrounds/hearth-embers.jpg', 'tv:theme/backgrounds/hearth-cabin.jpg', 'tv:theme/backgrounds/hearth-peaks.jpg', 'tv:theme/backgrounds/hearth-fireside.jpg', 'tv:theme/backgrounds/hearth-lanterns.jpg', 'tv:theme/backgrounds/hearth-ridge.jpg'];
  function lookWall() { var h = (T.settingsLook || {}).look; if (h === 'arcade' || h === 'glass') return 'look/' + h + '.jpg'; if (h === 'solid') return ''; var l = T.palettes && T.palettes[T.settings.look]; return l ? T.wallpaperUrl(l.wallpaper) : ''; }
  function nice(w) { var t = w.split('/').pop().replace(/^(builtin:|tv:)/, '').replace(/\.jpg$/, '').replace(/[-_]/g, ' '); return t.charAt(0).toUpperCase() + t.slice(1); }
  function wallName() { var w = T.settings.wallpaper, f = T.settings.followPc !== false && T.pcLook; return (w === 'pc' || !w) && f ? 'From my PC' : !w || w === 'look' || w === 'pc' ? 'The look\'s own' : nice(w); }
  function ago(t) { if (!t) return 'never'; var m = Math.round((Date.now() - t) / 60000); return m < 60 ? m + ' min ago' : m < 1440 ? Math.round(m / 60) + ' h ago' : Math.round(m / 1440) + ' days ago'; }
  function learnMac() {
    var sess = T.Media.session(); if (!sess) return;
    var host = sess.server.replace(/^https?:\/\//, '').split(/[:/]/)[0];
    T.call('learnMac', host).then(function (mac) { if (mac && /^[0-9a-f:]{17}$/i.test(mac)) { T.setState({ pcMac: mac }); T.toast('Hearth TV can now wake your PC'); } });
  }
  T.learnMac = learnMac;

  function editProfile(p) {
    T.open({
      id: 'prof', first: 'peName',
      render: function () {
        return '<div class="dim"><div class="dialog on-panel" style="width:700px"><span style="font-size:30px;font-weight:700">' + E(p.name) + '</span>' +
          '<button class="srow" data-f data-key="peName" data-act="name"><span style="flex:1" class="n">Name</span><span class="v">' + E(p.name) + ' ›</span></button>' +
          '<button class="srow" data-f data-key="peColor" data-act="color"><span style="flex:1" class="n">Colour</span><span style="width:36px;height:36px;border-radius:18px;background:' + E(p.color || T.PROFILE_COLORS[0]) + '"></span></button>' +
          '<button class="srow" data-f data-key="peMedia" data-act="media"><span style="flex:1"><span class="n" style="display:block">My Media sign-in</span><span class="w">' + (T.state.media && T.state.media['p:' + p.id] ? 'Its own account' : 'Shares the TV\'s') + '</span></span><span class="v">›</span></button>' +
          (T.profiles()[0].id !== p.id ? '<button class="btn small danger" data-f data-key="peDel" data-act="del">Remove this profile</button>' : '') +
          '<button class="btn small" data-f data-key="peBack" data-act="close">Done</button></div></div>';
      },
      act: function (act) {
        var save = function (np) { p = np; T.set('profiles', T.profiles().map(function (x) { return x.id === p.id ? p : x; })); };
        if (act === 'name') { T.close(); T.askText('Name', p.name, function (n) { if (n.trim()) save(Object.assign({}, p, { name: n.trim() })); T.render(); editProfile(p); }); return true; }
        if (act === 'color') { var i = T.PROFILE_COLORS.indexOf(p.color); save(Object.assign({}, p, { color: T.PROFILE_COLORS[(i + 1) % T.PROFILE_COLORS.length] })); T.renderLayer('peColor'); return true; }
        if (act === 'media') { T.close(); if (T.currentProfile().id !== p.id) { T.toast('Switch to ' + p.name + ' (Who\'s watching) to sign it in'); return true; } mediaSignIn(true); return true; }
        if (act === 'del') { T.set('profiles', T.profiles().filter(function (x) { return x.id !== p.id; })); if (T.state.profile === p.id) T.setState({ profile: T.profiles()[0].id }); T.close(); T.render(); T.toast('Removed ' + p.name); return true; }
        return false;
      }
    });
  }

  // ---------- My Media sign-in (Jellyfin: Quick Connect or name and password; Plex: plex.tv/link) ----------
  function mediaSignIn(forProfile) {
    var M = T.Media, app = T.settings.media.app;
    if (app === 'plex') {
      M.plexStart().then(function (pin) {
        var stop = false;
        T.open({ id: 'plex', first: 'plBack', onClose: function () { stop = true; },
          render: function () { return '<div class="dim"><div class="dialog on-panel" style="width:820px;align-items:center;text-align:center"><span style="font-size:32px;font-weight:700">Sign in to Plex</span><span class="soft" style="font-size:20px">On your phone or PC, open <b>plex.tv/link</b> and type this code</span><span style="font-size:84px;font-weight:700;letter-spacing:.18em;color:var(--focus)">' + E(pin.code) + '</span><span class="muted" style="font-size:17px">Waiting for Plex…</span><button class="btn small" data-f data-key="plBack" data-act="close">Cancel</button></div></div>'; } });
        var poll = function () { if (stop) return; M.plexPoll(pin, forProfile).then(function (ok) { if (ok) { T.close(); T.toast('Signed in to Plex'); T.render(); } else setTimeout(poll, 2500); }).catch(function (e) { T.close(); T.toast('Plex: ' + e.message); }); };
        setTimeout(poll, 2500);
      }).catch(function (e) { T.toast('Couldn\'t reach Plex: ' + e.message); });
      return;
    }
    T.toast('Looking for Jellyfin on your network…');
    M.jfServers().then(function (servers) {
      var list = servers.map(function (x) { return { id: x.url, label: x.name, desc: x.url }; });
      list.push({ id: 'type', label: 'Type the address', desc: 'Your PC\'s address, for example 192.168.1.20 (http:// and :8096 are added for you)' });
      T.pickFrom('Your PC\'s Jellyfin', list, '', function (x) {
        var go = function (server) { server = server.replace(/\/$/, ''); if (!/^https?:\/\//i.test(server)) server = 'http://' + server; if (!/:\d+$/.test(server.replace(/^https?:\/\//i, '')) && !/^https:/i.test(server)) server += ':8096'; M.serverName = x.label; signInJellyfin(server, forProfile); };
        if (x.id === 'type') T.askText('Jellyfin\'s address', '', function (t) { if (t.trim()) go(t.trim()); }); else go(x.id);
      });
    });
  }
  T.mediaSignIn = mediaSignIn;
  function signInJellyfin(server, forProfile) {
    var M = T.Media;
    M.jfQuickStart(server).then(function (q) {
      var stop = false;
      T.open({ id: 'qc', first: 'qcPw', onClose: function () { stop = true; },
        render: function () {
          return '<div class="dim"><div class="dialog on-panel" style="width:900px;align-items:center;text-align:center"><span style="font-size:32px;font-weight:700">Sign in to Jellyfin</span>' +
            '<span class="soft" style="font-size:20px;line-height:1.5">On your PC: Jellyfin (Hearth Server) › your profile › <b>Quick Connect</b>, and type this code</span>' +
            '<span style="font-size:84px;font-weight:700;letter-spacing:.18em;color:var(--focus)">' + E(q.Code) + '</span><span class="muted" style="font-size:17px">Waiting for your PC…</span>' +
            '<div style="display:flex;gap:12px"><button class="btn small" data-f data-key="qcPw" data-act="pw">Use a name and password instead</button><button class="btn small" data-f data-key="qcBack" data-act="close">Cancel</button></div></div></div>';
        },
        act: function (act) { if (act === 'pw') { T.close(); passwordSignIn(server, forProfile); return true; } return false; }
      });
      var poll = function () { if (stop) return; M.jfQuickPoll(server, q.Secret, forProfile).then(function (ok) { if (ok) { T.close(); T.toast('Signed in to your PC\'s Jellyfin'); learnMac(); T.render(); } else setTimeout(poll, 2500); }).catch(function () { setTimeout(poll, 4000); }); };
      setTimeout(poll, 2500);
    }).catch(function () { passwordSignIn(server, forProfile); });
  }
  function passwordSignIn(server, forProfile) {
    T.askText('Jellyfin user name', '', function (user) {
      T.askText('Password for ' + user, '', function (pw) {
        T.Media.jfLogin(server, user, pw, forProfile).then(function () { T.toast('Signed in as ' + user); learnMac(); T.render(); }).catch(function (e) { T.toast(e.message); });
      }, { secret: true, ok: 'Sign in' });
    });
  }

  // ---------- Hearth Link ----------
  function refreshLink() { return T.call('link', 'status', '{}').then(function (r) { if (r && r.ok) T.data.link = r.data; if (T.cur === 'settings' && !T.layer) T.render(); }); }
  T.pairDialog = pairDialog;
  function pairDialog() {
    var mine = true, code = '', stop = false, other = null, status = '';
    var open = function () { T.call('link', 'pair.open', JSON.stringify({ mine: mine })).then(function (r) { var d = r && r.ok ? r.data : {}; code = d.code || d.lanCode || (d.pairing && d.pairing.code) || ''; T.renderLayer(); }); };
    T.open({
      id: 'pair', first: 'pkMine', onClose: function () { stop = true; T.call('link', 'pair.close', '{}'); },
      render: function () {
        var c = String(code).replace(/\D/g, '');
        return '<div class="dim"><div class="dialog on-panel" role="dialog" aria-label="Pair a device" style="width:880px;align-items:center;text-align:center"><span style="font-size:32px;font-weight:700">Pair with Hearth Link</span>' +
          '<span class="soft" style="font-size:19px">On your PC, phone or handheld: Hearth Link › Add a device › type this code</span>' +
          '<span style="font-size:84px;font-weight:700;letter-spacing:.18em;font-variant-numeric:tabular-nums;color:var(--focus);padding:10px 0">' + (c ? E(c.slice(0, 3) + ' ' + c.slice(3)) : '······') + '</span>' +
          '<div style="display:flex;gap:12px"><button class="chip' + (mine ? ' on' : '') + '" style="height:52px;padding:0 24px;border-radius:26px" data-f data-key="pkMine" data-act="mine">My device</button><button class="chip' + (!mine ? ' on' : '') + '" style="height:52px;padding:0 24px;border-radius:26px" data-f data-key="pkFriend" data-act="friend">A friend\'s device</button></div>' +
          '<span class="muted" style="font-size:16px">' + E(status || (mine ? 'Joins your set: it connects to all your other paired devices too' : 'Kept separate from your own devices')) + '</span>' +
          '<div style="display:flex;gap:12px;margin-top:8px"><button class="btn small" data-f data-key="pkType" data-act="type">Type the other device\'s code instead</button><button class="btn small" data-f data-key="pkClose" data-act="close">Close</button></div></div></div>';
      },
      act: function (act) {
        if (act === 'mine' || act === 'friend') { mine = act === 'mine'; open(); return true; }
        if (act === 'type') {
          var near = ((T.data.link || {}).nearby || []).filter(function (n) { return n.pairing; });
          var pick = function (dev) { T.close(); T.askText('The 6-digit code ' + dev.name + ' shows', '', function (t) { T.toast('Pairing with ' + dev.name + '…'); T.call('link', 'pair.join', JSON.stringify({ id: dev.id, addr: dev.addr, code: t.replace(/\D/g, ''), mine: mine })).then(function (r) { T.toast(r && r.ok ? 'Paired ✓ with ' + dev.name : (r && r.error) || 'Didn\'t pair'); refreshLink(); }); }, { digits: true, ok: 'Pair' }); };
          if (!near.length) { status = 'On the other device: Settings › Hearth Link › Pair a device first'; T.renderLayer(); refreshLink(); return true; }
          if (near.length === 1) pick(near[0]); else T.pickFrom('Which device?', near.map(function (n) { return { id: n.id, label: n.name, desc: [n.kind, n.edition].filter(Boolean).join(' · '), n: n }; }), '', function (x) { pick(x.n); });
          return true;
        }
        return false;
      }
    });
    open();
    var poll = function () { if (stop) return; T.call('link', 'status', '{}').then(function (r) { var d = r && r.ok ? r.data : null; if (d) { T.data.link = d; var ev = d.pairEvent || d.event; if (ev && ev.text) { status = ev.text; T.renderLayer(); } if (ev && /Paired/.test(ev.text || '')) { setTimeout(function () { T.close(); T.render(); }, 1500); return; } } setTimeout(poll, 2000); }); };
    setTimeout(poll, 2000);
  }
  function deviceMenu(p) {
    T.open({ id: 'dev', first: 'dvBack',
      render: function () { return '<div class="dim"><div class="dialog on-panel" style="width:640px"><span style="font-size:30px;font-weight:700">' + E(p.name) + '</span><span class="muted" style="font-size:18px">' + (p.friend ? 'A friend\'s device' : 'Your device') + (p.introducedBy ? ' · paired through ' + E(p.introducedBy) : '') + '</span><button class="btn small danger" data-f data-key="dvUnpair" data-act="unpair">Unpair</button><button class="btn small" data-f data-key="dvBack" data-act="close">↩ Back</button></div></div>'; },
      act: function (act) { if (act === 'unpair') { T.call('link', 'unpair', JSON.stringify({ id: p.id })).then(function () { T.close(); T.toast('Unpaired ' + p.name); refreshLink(); }); return true; } return false; }
    });
  }
  /** The pointer as websites show it, at its size (pointer.html draws the same arrow). */
  function pointerPic(size) {
    var px = { s: 34, m: 48, l: 66 }[size] || 48;
    return '<span style="width:68px;height:68px;margin:0 -17px;flex:none;display:flex;align-items:center;justify-content:center;border-radius:var(--r);background:var(--bg)"><svg viewBox="0 0 24 24" width="' + px + '" height="' + px + '" style="overflow:visible;filter:drop-shadow(0 2px 4px rgba(0,0,0,.6))"><path d="M3 2 L3 19.2 L7.6 15 L10.7 21.8 L13.6 20.5 L10.6 13.9 L16.8 13.9 Z" fill="var(--focus)" stroke="#fff" stroke-width="1.7" stroke-linejoin="round"/></svg></span>';
  }
  function buttonGuide() {
    var rows = [['OK / A', 'Open, play, change a setting'], ['◀ ▶ ▲ ▼', 'Move around · in the player, skip 1 minute with the buttons, 10 s with ◀ ▶ in Theater'], ['Back / B', 'Back one step · closes a pop-up'], ['Home', 'Always comes back to Hearth TV\'s Home'], ['☰ Menu / Start', 'Options: pin, mark watched, remove'], ['Input', 'Switch input'], ['Mic / Search', 'Search (hold the mic to talk)'], ['Play/Pause / X', 'Play or pause'], ['On a website', 'A pointer: ▲▼◀▶ move, OK clicks, hold OK to right-click, CH +/− scroll, hold ↩ for page mode']];
    T.open({ id: 'guide', first: 'gBack', render: function () { return '<div class="dim"><div class="dialog on-panel" style="width:1000px"><span style="font-size:30px;font-weight:700">Button guide</span>' + rows.map(function (r) { return '<div style="display:flex;gap:24px;font-size:20px;padding:6px 0"><span style="width:240px;font-weight:700">' + E(r[0]) + '</span><span class="soft">' + E(r[1]) + '</span></div>'; }).join('') + '<button class="btn small" data-f data-key="gBack" data-act="close">Done</button></div></div>'; } });
  }

  // ---------- TV Cleanup ----------
  var GROUPS = [
    { id: 'ads', name: 'Ads and sponsored rows', why: 'Google TV and TCL promotions on the home screen and in menus', bad: true },
    { id: 'acr', name: 'Screen tracking (ACR)', why: 'TCL reading what is on screen to target ads', bad: true },
    { id: 'tcl', name: 'TCL Channel and extras', why: 'Free ad channels and preinstalled TCL apps', bad: true },
    { id: 'home', name: 'Google TV home screen', why: 'Kept installed as a backup if Hearth TV ever fails to start', bad: true, onLabel: 'Home screen', offLabel: 'Backup only' },
    { id: 'voice', name: 'Voice search on the remote', why: 'The mic button on the remote' },
    { id: 'updates', name: 'System updates', why: 'Google and TCL updates; Hearth TV checks after each one' }
  ];
  function cleanupHtml() {
    var st = ST.clean || {}, dirty = GROUPS.filter(function (g) { return g.bad && st[g.id] && st[g.id].present && st[g.id].on; });
    var checked = T.state.cleanupChecked ? 'Last checked ' + ago(T.state.cleanupChecked) + '.' : 'Last checked today, after the TV started.';
    var ok = !dirty.length;
    var h = '<section class="panel on-panel" style="padding:24px 32px;display:flex;align-items:center;gap:26px"><span style="width:64px;height:64px;border-radius:32px;background:' + (ok ? 'rgba(76,195,138,.16)' : 'rgba(245,165,36,.16)') + ';display:flex;align-items:center;justify-content:center;flex:none;font-size:30px;font-weight:700;color:' + (ok ? 'var(--ok)' : 'var(--warn)') + '">' + (ok ? '✓' : '!') + '</span>' +
      '<div style="flex:1;display:flex;flex-direction:column;gap:6px"><span style="font-size:26px;font-weight:700">' + (ok ? 'Your TV is clean' : dirty.length === 4 ? 'Everything is back the way TCL shipped it' : dirty.length + (dirty.length === 1 ? ' thing is' : ' things are') + ' turned back on') + '</span>' +
      '<span class="muted" style="font-size:22px">' + E(ok ? 'No ads, no sponsored rows, no screen tracking. ' + checked : dirty.map(function (g) { return g.name; }).join(', ')) + '</span></div>' +
      '<button class="btn qbtn" style="min-width:220px" data-f data-key="cCheck" data-act="cCheck">' + (ST.checking ? 'Checking…' : 'Check again now') + '</button></section>';
    if (ST.adb === false) h += '<div class="panel" style="padding:16px 24px;border-color:var(--warn);font-size:22px;line-height:1.5" class="soft">Hearth TV can\'t reach the TV\'s network debugging, so switches here can\'t change the TV yet. Turn on <b>Settings › System › Developer options › Network debugging</b> on the TV (or run the install script from your laptop again), then press Check again now and pick <b>Always allow</b>.</div>';
    GROUPS.forEach(function (g) {
      var gs = st[g.id] || {}, present = g.id === 'updates' || gs.present !== false || !T.N, on = g.id === 'updates' ? true : gs.on !== undefined ? gs.on : !g.bad;
      var label = !present ? 'Not on this TV' : on ? (g.onLabel || 'On') : (g.offLabel || 'Off');
      var bad = g.bad && on && present;
      h += '<button class="srow" data-f data-key="cg' + g.id + '" data-act="cToggle" data-arg="' + g.id + '" aria-label="' + E(g.name + ': ' + label) + '"><span style="flex:1;display:flex;flex-direction:column;gap:4px"><span class="n">' + E(g.name) + '</span><span class="w">' + E(g.why) + '</span></span>' +
        '<span style="font-size:21px;font-weight:600;min-width:170px;text-align:right;color:' + (bad ? 'var(--warn)' : on && present ? 'var(--ok)' : 'var(--muted)') + '">' + label + '</span><span class="sw' + (on && present ? ' on' : '') + (bad ? ' warn' : '') + '"></span></button>';
    });
    var w = T.settings.cleanup.watch !== false;
    h += '<button class="srow" data-f data-key="cgwatch" data-act="cWatch"><span style="flex:1;display:flex;flex-direction:column;gap:4px"><span class="n">Watch for things turning back on</span><span class="w">Checks each time the TV starts and after updates</span></span><span style="font-size:21px;font-weight:600;min-width:170px;text-align:right;color:' + (w ? 'var(--ok)' : 'var(--muted)') + '">' + (w ? 'On' : 'Off') + '</span><span class="sw' + (w ? ' on' : '') + '"></span></button>';
    h += '<div style="display:flex;align-items:center;gap:24px;padding-top:6px"><span class="soft" style="flex:1;font-size:22px;line-height:1.5">Nothing is deleted, only switched off. If a Google or TCL update turns something back on, Hearth TV switches it off again and tells you.</span><button class="btn qbtn danger" data-f data-key="cRestore" data-act="cRestore">Put everything back</button></div>';
    return h;
  }
  function cleanupSet(g, on) {
    T.call('cleanupSet', g, on).then(function (r) {
      if (r && r.adb === false) { ST.adb = false; T.toast(r.message); T.render(); return; }
      var want = Object.assign({}, T.settings.cleanup); want[g] = on; T.set('cleanup', want);
      ST.clean = T.json('cleanupStatus'); T.render(); var gr = GROUPS.filter(function (x) { return x.id === g; })[0];
      T.toast((gr ? gr.name : g) + ' turned ' + (on ? 'on' : 'off') + (r && r.message ? ' · ' + r.message : ' · saved'));
    });
  }

  // ---------- The page ----------
  /** Opens a section, or a page inside one. */
  function open(name, focus) {
    var p = R.place(name) || { sec: 'Personalization', page: '' };
    ST.page = p.sec; ST.sub = p.page; ST.find = ''; ST.top = true;
    if (p.sec === 'Your devices') refreshLink();
    if (p.sec === 'Bluetooth & devices') ST.ctrls = T.json('controllers');
    if (p.sec === 'Network & internet' && !T.quick.wifi) T.call('wifiName').then(function (n) { if (n) { T.quick.wifi = n; redraw(); } });
    if (p.page === 'TV Cleanup') T.call('adbReachable').then(function (r) { ST.adb = r === true; if (ST.sub === 'TV Cleanup') redraw(); });
    if (T.cur !== 'settings') return;
    T.render(focus || 'n' + p.sec);
    if (!focus && ST.sub) T.focus(firstRow());
  }
  function firstRow() { var e = document.querySelector('.setmain [data-f]:not([data-key="setup1"])'); return e && e.getAttribute('data-key'); }
  function control(r) {
    if (r.kind === 'toggle') return '<span class="sw' + (r.on ? ' on' : '') + '"></span>';
    if (r.kind === 'drop' || r.kind === 'button') {
      if (r.good && r.kind === 'button') return '<span class="setval good nw">' + E(r.val) + '</span>' + T.ic('right', 26);
      if (r.bad) return '<span class="setval bad nw">' + E(r.val) + '</span>' + T.ic('right', 26);
      return '<span class="hdrop"' + (r.update ? ' data-update' : '') + '><span class="nw" style="max-width:420px">' + E(r.val) + '</span>' + T.ic(r.kind === 'drop' || r.down ? 'down' : 'right', 23) + '</span>';
    }
    return '<span class="setval nw' + (r.good ? ' good' : r.bad ? ' bad' : '') + '">' + E(r.val || '') + '</span>';
  }
  function rowHtml(r, i) {
    var words = '<span class="w2"><b>' + E(r.name) + '</b>' + (r.why ? '<span>' + E(r.why) + '</span>' : '') + '</span>';
    var pic = r.swatch ? '<span style="width:34px;height:34px;border-radius:var(--pill);background:' + E(r.swatch) + ';flex:none"></span>' : r.pointer ? pointerPic(r.pointer) : T.ic(r.icon || 'info', 34);
    if (r.kind === 'accents') {
      var lit = R.litAccent((T.settingsLook || {}).look, (T.settingsLook || {}).accent);
      return '<div class="hrow">' + pic + words + '<span class="accents">' + R.ACCENTS.map(function (a, k) { var at = a[1] === lit; return '<button class="' + (at ? 'at' : '') + '" aria-label="' + a[0] + (at ? ', picked' : '') + '" style="background:' + a[1] + '" data-f data-key="ac' + k + '" data-act="accent" data-arg="' + k + '"></button>'; }).join('') + '</span></div>';
    }
    // rows that only say something can be reached (the page scrolls to them) but OK does nothing
    return '<button class="hrow' + (r.kind === 'cant' || (r.kind === 'button' && !r.fn) ? ' cant' : '') + '" ' + (r.kind === 'toggle' ? 'role="switch" aria-checked="' + !!r.on + '" ' : '') + (r.kind === 'cant' ? 'aria-disabled="true" ' : '') + 'data-f data-key="' + keyOf(r) + '" data-act="row" data-arg="' + i + '">' + pic + words + control(r) + '</button>';
  }
  function looksHtml() {
    var at = (T.settingsLook || {}).look;
    var P = {
      arcade: ['linear-gradient(120deg,#0d0b16,#4a0f3a)', '<i style="inset:22% 18% 34%;border:3px solid #23d3ee;border-radius:4px 18px 4px 18px"></i><i style="left:0;right:0;bottom:17%;height:4px;background:#ff2e88;box-shadow:0 0 12px #ff2e88"></i>'],
      glass: ['linear-gradient(130deg,#2d7bf0,#d8325f 60%,#d9822e)', '<i style="inset:20% 18% 34%;border:2px solid rgba(255,255,255,.75);background:rgba(255,255,255,.25);border-radius:16px"></i><i style="left:28%;right:28%;bottom:8%;height:15%;background:rgba(255,255,255,.4);border-radius:20px"></i>'],
      solid: ['#14171d', '<i style="inset:20% 18% 34%;background:#2b303a;border-radius:10px"></i><i style="left:0;right:0;bottom:0;height:16%;background:#2b303a"></i>']
    };
    return '<div class="lookrow" aria-label="Look">' + Object.keys(P).map(function (k) {
      var name = window.HearthTVLooks.LOOKS[k].label;
      return '<button class="card" aria-label="' + name + (at === k ? ', picked' : '') + '" data-f data-key="look-' + k + '" data-act="look" data-arg="' + k + '"><span class="pic' + (at === k ? ' at' : '') + '" style="background:' + P[k][0] + '">' + P[k][1] + '</span><b>' + name + '</b></button>';
    }).join('') + '</div>';
  }
  /** Rows as cards: a heading, a note or the looks end one card and start the next; Follow my PC has its own. */
  function rowsHtml(rows) {
    var out = '', card = '', one = false, flush = function () { if (card) out += '<div class="hcard setcard' + (one ? ' one' : '') + '">' + card + '</div>'; card = ''; one = false; };
    rows.forEach(function (r, i) {
      if (r.kind === 'head') { flush(); out += '<span class="sethead">' + E(r.name) + '</span>'; return; }
      if (r.kind === 'note') { flush(); out += '<span class="setnote">' + E(r.name) + '</span>'; return; }
      if (r.kind === 'looks') { flush(); out += looksHtml(); return; }
      if (r.name === 'Follow my PC') { flush(); one = true; card = rowHtml(r, i); flush(); return; }
      card += rowHtml(r, i);
    });
    flush(); return out;
  }
  function foundHtml() {
    var kids = R.rank(T.settingsIndex(), ST.find, function (x) { return x.name; }, function (x) { return x.more; }).slice(0, 20); ST.found = kids;
    if (!kids.length) return '<span class="setnote">No setting matches "' + E(ST.find) + '". Try another word, or look through the sections at the side.</span>';
    return '<div class="hcard setcard">' + kids.map(function (x, i) { return '<button class="hrow" data-f data-key="fs' + i + '" data-act="found" data-arg="' + i + '">' + T.ic(x.icon || 'settings', 34) + '<span class="w2"><b>' + E(x.name) + '</b><span>' + E(x.sec + (x.page ? ' › ' + x.page : '')) + '</span></span>' + T.ic('right', 26) + '</button>'; }).join('') + '</div>';
  }
  T.screen('settings', {
    first: 'nPersonalization',
    enter: function (name, back) {
      ST.clean = T.json('cleanupStatus'); ST.ctrls = T.json('controllers'); ST.index = null; T.readPc();
      if (!back) { ST.sub = ''; ST.find = ''; ST.jump = true; T.said = ''; if (name) open(name); else if (!ST.page) open('Personalization'); }
      if (T.n('linkAvailable')) refreshLink();
    },
    linkSeen: function () { if (ST.page === 'Your devices' || ST.page === 'Personalization') { var j = JSON.stringify(T.data.link && T.data.link.peers); if (j !== ST.peers) { ST.peers = j; redraw(); } } },
    back: function () {
      if (ST.find) { ST.find = ''; T.render('setfind'); return true; }
      if (ST.sub) { var was = ST.sub; ST.sub = ''; ST.top = true; T.render(was === 'Hearth OS looks' ? 's-every-hearth-os-look' : 's-' + R.slug(was)); return true; }
      return false;
    },
    render: function () {
      var m = document.querySelector('.setmain'), side = document.querySelector('.setside'); ST.keep = [ST.top || !m ? 0 : m.scrollTop, side ? side.scrollTop : 0]; ST.top = false;
      var sec = R.SECTIONS.filter(function (x) { return x.id === ST.page; })[0] || R.SECTIONS[3], hearth = false;
      var out = '<div class="screen"><section class="hpanel dense setp" aria-label="Settings"><nav class="setside" aria-label="Sections" data-scrolly><button class="hwell" aria-label="Find a setting" data-f data-key="setfind" data-act="find">' + T.ic('search', 28) + (ST.find ? '<span class="nw">' + E(ST.find) + '</span>' : '<span class="muted">Find a setting</span>') + '</button><div class="hside">';
      R.SECTIONS.forEach(function (x) {
        if (x.hearth && !hearth) { hearth = true; out += '<span class="hhead">Hearth</span>'; }
        out += '<button class="hsec' + (x.id === sec.id && !ST.find ? ' hon' : '') + '" data-f data-key="n' + E(x.id) + '" data-act="page" data-arg="' + E(x.id) + '">' + T.ic(x.icon, 28) + E(x.id) + '</button>';
      });
      out += '</div></nav><main class="setmain" data-scrolly>';
      if (ST.find) out += '<div class="settop"><span><h1>Found</h1><span class="muted">For "' + E(ST.find) + '"</span></span></div>' + foundHtml();
      else {
        out += '<div class="settop">' + (ST.sub ? '<button class="btn square" aria-label="Back to ' + E(ST.page) + '" data-f data-key="setup1" data-act="up">' + T.ic('back', 32) + '</button>' : '') + '<span><h1>' + E(ST.sub || sec.id) + '</h1><span class="muted">' + E(ST.sub ? 'In ' + sec.id : sec.about) + '</span></span></div>';
        ST.rows = ST.sub === 'TV Cleanup' ? [] : pageRows(ST.sub || sec.id);
        out += ST.sub === 'TV Cleanup' ? cleanupHtml() : rowsHtml(ST.rows);
      }
      return out + '</main></section>' + T.footer() + '</div>';
    },
    after: function () {
      var m = document.querySelector('.setmain'), side = document.querySelector('.setside');
      [m, side].forEach(function (e, i) { if (e && ST.keep[i]) { e.style.scrollBehavior = 'auto'; e.scrollTop = ST.keep[i]; e.style.scrollBehavior = ''; } });
      // opened from the bar or another page: the section that's open is chosen, not the bar
      if (!ST.jump) return;
      ST.jump = false;
      setTimeout(function () { if (T.cur === 'settings' && !T.layer && /^(bar-|flame|gear|profile|nPersonalization|$)/.test(T.focusKey() || '')) T.focus(ST.sub ? firstRow() : 'n' + ST.page); }, 0);
    },
    key: function (k, e) {
      // ▶ from the sections goes to the page's first row; ◀ from a row goes back to the section that's open
      var at = T.focusKey() || '', el = e && document.querySelector('.setp .focused');
      if (e && k === 'ArrowRight' && el && el.closest('.setside')) return T.focus(firstRow());
      if (e && k === 'ArrowLeft' && el && el.closest('.setmain') && !/^(look-(glass|solid)|ac[1-5]|cRestore)$/.test(at)) return T.focus('n' + ST.page);
      // a keyboard types straight into Find a setting
      if (!e || at !== 'setfind') return false;
      if (k.length === 1 && /[\w ]/.test(k) && !(k === ' ' && !ST.find)) { ST.find = (ST.find + k.toLowerCase()).slice(0, 40); T.render('setfind'); return true; }
      if (k === 'Backspace' && ST.find) { ST.find = ST.find.slice(0, -1); T.render('setfind'); return true; }
      return false;
    },
    act: function (act, arg) {
      if (act === 'page') { open(arg); return true; }
      if (act === 'up') { T.back(); return true; }
      if (act === 'find') { T.askText('Find a setting', ST.find, function (t) { ST.find = t.trim(); ST.top = true; T.render(ST.find ? 'fs0' : 'setfind'); }, { ok: 'Find' }); return true; }
      if (act === 'found') { var x = ST.found[Number(arg)]; if (x) open(x.page || x.sec, x.key); return true; }
      if (act === 'look') { T.pickOwn({ hearthLook: arg }, 'Look: ' + window.HearthTVLooks.LOOKS[arg].label); return true; }
      if (act === 'accent') { var a = R.ACCENTS[Number(arg)]; T.pickOwn({ accent: a[1] }, 'Accent: ' + a[0]); return true; }
      if (act === 'row') {
        var r = ST.rows[Number(arg)]; if (!r) return true;
        if (r.kind === 'cant') { T.toast(r.why); return true; }
        if (!r.fn) { if (r.kind === 'button') T.toast('Pick a Hearth OS look first'); return true; }
        var res = r.kind === 'toggle' ? r.fn(!r.on) : r.fn();
        if (res !== false && r.kind === 'toggle') T.toast(r.name + ' ' + (!r.on ? 'on' : 'off') + ' · saved');
        if (!T.layer && T.cur === 'settings' && !ST.sub) T.render(); else if (!T.layer && T.cur === 'settings') redraw();
        return true;
      }
      if (act === 'cCheck') {
        ST.checking = true; T.render('cCheck');
        T.call('cleanupCheck').then(function (r) { ST.checking = false; ST.adb = r && r.adb; ST.clean = T.json('cleanupStatus'); T.loadSettings(); T.toast(r && r.fixed && r.fixed.length ? 'Switched off again: ' + r.fixed.join(', ') : 'Check finished · nothing new turned on'); T.render('cCheck'); });
        return true;
      }
      if (act === 'cToggle' && arg === 'updates') { T.toast('Hearth TV never switches off the TV\'s own updates: it checks after each one instead'); return true; }
      if (act === 'cToggle') { var gs = (ST.clean || {})[arg] || {}; if (gs.present === false) { T.toast('Nothing from this group is on this TV'); return true; } cleanupSet(arg, !gs.on); return true; }
      if (act === 'cWatch') { T.set('cleanup.watch', !(T.settings.cleanup.watch !== false)); T.render('cgwatch'); return true; }
      if (act === 'cRestore') {
        T.open({ id: 'restore', first: 'rsKeep',
          render: function () { return '<div class="dim"><div class="dialog on-panel" role="dialog" aria-label="Put everything back?" style="width:760px"><span style="font-size:32px;font-weight:700">Put everything back?</span><span class="soft" style="font-size:19px;line-height:1.5">This turns the ads, TCL\'s screen tracking and TCL\'s extras back on, and makes Google TV the home screen again. Hearth TV stays installed, so you can clean up again any time.</span><div style="display:flex;gap:14px;padding-top:12px"><button class="btn primary" style="flex:1" data-f data-key="rsKeep" data-act="close">Keep it clean</button><button class="btn danger" style="flex:1" data-f data-key="rsDo" data-act="do">Put everything back</button></div></div></div>'; },
          act: function (a) { if (a === 'do') { T.close(); ['ads', 'acr', 'tcl', 'home', 'voice', 'updates'].forEach(function (g) { cleanupSet(g, true); }); T.toast('Everything is back · Google TV is the home screen again'); return true; } return false; }
        });
        return true;
      }
      return false;
    }
  });
})();
