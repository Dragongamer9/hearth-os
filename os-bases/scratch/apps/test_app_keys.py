#!/usr/bin/env python3
"""Each app's own word (app-keys.py) goes by what's built, the names brand.py puts in too: in a small project of its own, so nothing here is touched.  test_app_keys.py"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
os.environ.update(GIT_CONFIG_GLOBAL='/dev/null', GIT_CONFIG_SYSTEM='/dev/null')
with tempfile.TemporaryDirectory() as d:
    def put(f, text):
        p = os.path.join(d, f)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, 'w', encoding='utf-8').write(text)

    def git(*a):
        subprocess.run(['git', '-C', d, '-c', 'user.name=t', '-c', 'user.email=t@t', *a], check=True, capture_output=True)

    def keys(*a):
        return dict(l.split() for l in subprocess.run([sys.executable, '-B', d + '/os-bases/scratch/apps/app-keys.py', *a], capture_output=True, text=True, check=True).stdout.splitlines())

    for f in ('os-bases/scratch/apps/app-keys.py', 'os-bases/scratch/brand.py', 'os-bases/scratch/names.list'):
        os.makedirs(os.path.dirname(os.path.join(d, f)), exist_ok=True)
        shutil.copy(os.path.join(HERE, '../../..', f), os.path.join(d, f))
    put('os-bases/scratch/apps/apps.list', 'hearth-one hearth-one hearth-one rust bin\nhearth-two hearth-two hearth-two rust bin\n')
    for a, words in (('one', 'Welcome to Hearth OS'), ('two', 'Good morning')):
        put('hosts/hearth-%s/Cargo.toml' % a, '[package]\nname = "hearth-%s"\n' % a)
        put('hosts/hearth-%s/src/main.rs' % a, 'fn main() { println!("%s"); }\n' % words)
    git('init', '-q')
    git('add', '-A')
    git('commit', '-qm', 'x')
    brand = [sys.executable, '-B', d + '/os-bases/scratch/brand.py']
    before = keys()
    subprocess.run(brand, check=True, capture_output=True)
    after = keys()
    assert before['hearth-one'] != after['hearth-one'], 'the one that says the name is built again with the new one'
    assert before['hearth-two'] == after['hearth-two'], "the one that doesn't say it isn't"
    assert keys('HEAD~0') == before, 'an older commit is as it was committed'
    # another word in brand.py: only what says it
    p = d + '/os-bases/scratch/brand.py'
    t = open(p, encoding='utf-8').read()
    assert 'def branded(text):\n' in t
    open(p, 'w', encoding='utf-8').write(t.replace('def branded(text):\n', "def branded(text):\n    text = text.replace('Good morning', 'Good evening')\n"))
    subprocess.run(brand, check=True, capture_output=True)
    assert keys()['hearth-one'] == after['hearth-one'] and keys()['hearth-two'] == after['hearth-two'], 'a file without the name is never touched by brand.py'
    open(p, 'w', encoding='utf-8').write(t.replace('def branded(text):\n', "def branded(text):\n    text = text.replace('Welcome', 'Hello')\n"))
    git('checkout', 'hosts')
    subprocess.run(brand, check=True, capture_output=True)
    last = keys()
    assert last['hearth-one'] not in (after['hearth-one'], before['hearth-one']) and last['hearth-two'] == after['hearth-two'], 'a word changed in brand.py builds the one that says it again'
print("the apps' own words go by what brand.py puts in them")
