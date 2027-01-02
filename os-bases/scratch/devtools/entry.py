#!/usr/bin/env python3
"""What the Store's list says about the Developer tools:  entry.py VERSION FILE URL > entry.json"""
import hashlib
import json
import os
import sys

here = os.path.dirname(os.path.abspath(__file__))
version, file, url = sys.argv[1:4]
with open(file, 'rb') as f:
    sha = hashlib.file_digest(f, 'sha256').hexdigest()
commands = open(os.path.join(here, 'commands')).read().split()
print(json.dumps({
    'id': 'developer-tools', 'name': 'Developer tools', 'kind': 'app', 'author': 'Brackhorn', 'group': 'apps', 'icon': '{}', 'from': '#fb923c', 'to': '#9a3412',
    'tagline': 'A C and C++ compiler, CMake, make and pkg-config', 'card': 'Build C, C++ and Rust programs',
    'about': "What's needed to build programs on this PC: the compiler Brackhorn itself is made with (GCC), a linker, make, CMake, Ninja and pkg-config, and the headers of "
             "the system's own libraries: sound (ALSA), Wayland, X11, Vulkan, devices (libudev) and more. Cargo finds it by itself. It works in every terminal and for jobs in the "
             'background, without a password.',
    'licence': 'GPL-3.0-or-later', 'site': 'https://brackhorn.com', 'notes': [], 'open': 'brackhorn-terminal',
    'part': {'id': 'developer-tools', 'version': version, 'os': 'scratch', 'path': 'bin/cc', 'system': True, 'url': url, 'sha256': sha, 'size': os.path.getsize(file), 'notes': ['New in the Store']},
    'put': {'strip': 1, 'commands': {c: 'bin/' + c for c in commands}, 'check': ['cc', '--version']}}, indent=1))
