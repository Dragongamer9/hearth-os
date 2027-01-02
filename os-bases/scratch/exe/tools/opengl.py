#!/usr/bin/env python3
"""Writes src/opengl/calls.rs: every function of OpenGL a Windows program can ask for, and how what it's given travels.

    curl -O https://raw.githubusercontent.com/KhronosGroup/OpenGL-Registry/main/xml/gl.xml
    python3 -I tools/opengl.py gl.xml > src/opengl/calls.rs

Read from Khronos' own list (gl.xml, Apache-2.0). What's for phones only (OpenGL ES) is left out."""
import sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
WAY = {'i8': 'GLbyte', 'u8': 'GLboolean GLubyte', 'i16': 'GLshort', 'u16': 'GLushort GLhalfNV', 'f32': 'GLfloat GLclampf', 'f64': 'GLdouble GLclampd', 'i32': 'GLint GLsizei GLfixed GLclampx', 'u32': 'GLenum GLbitfield GLuint GLhandleARB',
       'u64': 'GLint64 GLint64EXT GLuint64 GLuint64EXT GLintptr GLintptrARB GLsizeiptr GLsizeiptrARB GLsync GLvdpauSurfaceNV GLeglImageOES GLeglClientBufferEXT GLVULKANPROCNV'}
WAY = {k: w for w, all in WAY.items() for k in all.split()}

def way(e):
    text, kind = ''.join(e.itertext()), e.findtext('ptype')
    if '*' in text or '[' in text: return 'u64'
    if kind is None and text.split()[0] == 'void': return '()'
    if kind and kind.startswith('GLDEBUGPROC'): return 'Back'
    return WAY[kind]

named, asked = set(), set()
for f in root.iter('feature'):
    if f.get('api') == 'gl': (named if f.get('number') in ('1.0', '1.1') else asked).update(c.get('name') for r in f.findall('require') for c in r.findall('command'))
for e in root.find('extensions'):
    if {'gl', 'glcore'} & set(e.get('supported').split('|')): asked.update(c.get('name') for r in e.findall('require') if r.get('api', 'gl') in ('gl', 'glcore') for c in r.findall('command'))
commands = {c.find('proto').findtext('name'): c for c in root.find('commands')}
print('''//! Every function of OpenGL, and how what it's given travels. Made by tools/opengl.py from Khronos' gl.xml
//! (Copyright 2013-2026 The Khronos Group Inc., Apache-2.0): not changed by hand.
//! `named`: one opengl32.dll itself has (OpenGL 1.1); `asked`: only to be had from wglGetProcAddress.

use super::*;

calls! {''')
for n in sorted(named | asked):
    c = commands[n]
    print(f"    {'named' if n in named else 'asked'} {n}({', '.join(f'a{i}: {way(p)}' for i, p in enumerate(c.findall('param')))}) -> {way(c.find('proto'))};")
print('}')
