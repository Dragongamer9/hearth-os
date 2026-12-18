'use strict';
// Which app this Electron runs: Hearth's own window (main.js), or, with --hearth-theater, Hearth Theater's windows
// (hosts/hearth-theater/electron, carried in resources/theater; started by /usr/bin/hearth-theater). One Chromium
// for both, so Theater draws wherever Hearth's Chromium window does (on Nvidia graphics too). docs/THEATER.md.
//
// Theater from the Hearth Store brings its own window app (its program sets HEARTH_THEATER_MAIN to the main.js next
// to it, only when this build has resources/theater-store-copy). If that one is missing or fails to load, the window
// app carried here runs instead (red flag 2: Theater always opens).
const path = require('path');

function builtInTheater(app) {
  return app.isPackaged ? path.join(process.resourcesPath, 'theater', 'electron', 'main.js') : path.join(__dirname, '..', '..', 'hearth-theater', 'electron', 'main.js');
}

const { storeTheater } = require('./theater-pick');

function startTheater() {
  const { app } = require('electron');
  const own = storeTheater(process.env);
  if (own) {
    try {
      require(own);
      console.error(`[theater] window app: the Hearth Store's copy (${own})`);
      return;
    } catch (e) {
      console.error(`[theater] the Hearth Store's window app didn't load (${e && e.message}); using the built-in one`);
    }
  }
  require(builtInTheater(app));
}

if (process.argv.includes('--hearth-theater')) {
  startTheater();
} else {
  require('./main.js');
}
