'use strict';
// Hearth Theater from the Hearth Store: which of its window apps start.js may load (hosts/hearth-theater/src/lib.rs
// window_app sets HEARTH_THEATER_MAIN). Only an absolute path to a main.js that is there, in a theater/electron folder
// with its ui/index.html beside it; anything else is '' and the built-in window app runs.
const fs = require('fs');
const path = require('path');

function storeTheater(env) {
  const m = String((env && env.HEARTH_THEATER_MAIN) || '');
  if (!m || !path.isAbsolute(m) || path.basename(m) !== 'main.js') return '';
  const dir = path.dirname(m);
  if (path.basename(dir) !== 'electron' || path.basename(path.dirname(dir)) !== 'theater') return '';
  try {
    if (!fs.statSync(m).isFile() || !fs.statSync(path.join(dir, '..', 'ui', 'index.html')).isFile()) return '';
  } catch { return ''; }
  return m;
}

module.exports = { storeTheater };
