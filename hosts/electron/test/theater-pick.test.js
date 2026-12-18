'use strict';
// Hearth Theater from the Hearth Store: only a real copy's window app is loaded; anything else is the built-in one.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { storeTheater } = require('../src/theater-pick');

test("the Store copy's window app, only when it's all there", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'theater-pick-'));
  const copy = path.join(root, 'parts', 'hearth-theater', '1.18.1');
  const main = path.join(copy, 'theater', 'electron', 'main.js');
  assert.strictEqual(storeTheater({}), '', 'not set: built-in');
  assert.strictEqual(storeTheater({ HEARTH_THEATER_MAIN: main }), '', 'missing: built-in');
  fs.mkdirSync(path.dirname(main), { recursive: true });
  fs.writeFileSync(main, '');
  assert.strictEqual(storeTheater({ HEARTH_THEATER_MAIN: main }), '', 'no ui/index.html: built-in');
  fs.mkdirSync(path.join(copy, 'theater', 'ui'), { recursive: true });
  fs.writeFileSync(path.join(copy, 'theater', 'ui', 'index.html'), '');
  assert.strictEqual(storeTheater({ HEARTH_THEATER_MAIN: main }), main);
  assert.strictEqual(storeTheater({ HEARTH_THEATER_MAIN: 'theater/electron/main.js' }), '', 'relative: built-in');
  const other = path.join(copy, 'theater', 'electron', 'other.js');
  fs.writeFileSync(other, '');
  assert.strictEqual(storeTheater({ HEARTH_THEATER_MAIN: other }), '', 'not main.js: built-in');
  fs.rmSync(root, { recursive: true, force: true });
});

test('start.js falls back to the built-in window app', () => {
  const s = fs.readFileSync(path.join(__dirname, '..', 'src', 'start.js'), 'utf8');
  assert.match(s, /try \{\s*require\(own\)/);
  assert.match(s, /require\(builtInTheater\(app\)\)/);
  assert.match(s, /require\('\.\/main\.js'\)/, "Hearth's own window still starts without --hearth-theater");
  const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));
  assert.ok(pkg.build.extraResources.some(r => r.to === 'theater-store-copy'), 'the mark the Store copy looks for');
});
