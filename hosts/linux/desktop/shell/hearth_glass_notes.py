#!/usr/bin/env python3
"""Notes for the glass desktop's Notes window (docs/mockups/mantel-glass, board 1).

Reads plain notes in ~/Documents/Notes. A file that can't be read is skipped and never written over.
Saving makes a new note; a name that's already there, or a file that can't be read, is left as it is.
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hearth_settings_io as io  # docs/SETTINGS-PERSISTENCE.md


def notes_dir(home=None):
    return os.path.join(home or os.path.expanduser('~'), 'Documents', 'Notes')


def _title_body(text, name):
    lines = [ln.strip() for ln in text.splitlines() if ln.strip()]
    title = (lines[0] if lines else name)[:80]
    body = lines[1][:160] if len(lines) > 1 else ''
    return title, body


def read_notes(directory):
    """The newest notes, or why the folder couldn't be read. Writes nothing."""
    if not os.path.isdir(directory):
        return {'ok': True, 'notes': [], 'missing': True, 'unreadable': False}
    try:
        names = os.listdir(directory)
    except OSError:
        return {'ok': False, 'error': "Notes couldn't be read. Nothing was changed.", 'notes': [], 'unreadable': True}
    notes, unreadable = [], False
    for name in names:
        if name.startswith('.') or not name.endswith(('.md', '.txt')) or name.endswith('.bak'):
            continue
        path = os.path.join(directory, name)
        if not os.path.isfile(path):
            continue
        try:
            with open(path, 'r', encoding='utf-8') as f:
                text = f.read()
        except (OSError, UnicodeError):
            unreadable = True
            continue
        title, body = _title_body(text, name)
        try:
            mtime = os.path.getmtime(path)
        except OSError:
            mtime = 0
        notes.append({'title': title, 'body': body, 'name': name, 'mtime': mtime})
    notes.sort(key=lambda n: n['mtime'], reverse=True)
    return {'ok': True, 'notes': notes[:12], 'missing': False, 'unreadable': unreadable}


def _safe_name(title):
    name = re.sub(r'[^\w .\'-]+', '', title, flags=re.UNICODE).strip().strip('.')[:60]
    return name or 'Note'


def save_note(directory, text):
    """A new note. Never replaces a file that is already there or that couldn't be read."""
    text = (text or '').strip()
    if not text:
        return {'ok': False, 'error': 'Type a note first.'}
    title = text.splitlines()[0].strip()[:60] or 'Note'
    path = os.path.join(directory, _safe_name(title) + '.md')
    if os.path.lexists(path):
        try:
            with open(path, 'r', encoding='utf-8') as f:
                f.read()
        except (OSError, UnicodeError):
            return {'ok': False, 'error': "That note couldn't be read, so it was left as it is."}
        return {'ok': False, 'error': 'A note with that name is already there. It was left as it is.'}
    try:
        os.makedirs(directory, exist_ok=True)
    except OSError:
        return {'ok': False, 'error': "The note couldn't be saved."}
    body = text if text.endswith('\n') else text + '\n'
    try:
        io.write_text(path, body)
    except OSError:
        return {'ok': False, 'error': "The note couldn't be saved."}
    return {'ok': True, 'name': os.path.basename(path)}


def main():
    directory = notes_dir()
    if len(sys.argv) > 1 and sys.argv[1] == 'read':
        out = read_notes(directory)
    else:
        try:
            req = json.loads(sys.stdin.readline() or '{}')
        except ValueError:
            req = {}
        if req.get('op') == 'save':
            out = save_note(directory, req.get('text') or '')
        else:
            out = read_notes(directory)
    sys.stdout.write(json.dumps(out))
    return 0


if __name__ == '__main__':
    sys.exit(main())
