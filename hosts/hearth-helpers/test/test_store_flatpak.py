"""hearth-flatpak, hearth-flatpak-perms and hearth-store-units, both ways. `flatpak` and `systemctl` are stand-ins that
write down what they were asked."""
import json
import os
import unittest

from pair import Pair

FLATPAK = r'''#!/bin/sh
echo "$*" >> "$HOME/asked"
case "$*" in
  "remotes --user"*) echo "$USER_REMOTES";;
  "remotes --system"*) echo flathub; echo beta;;
  --version) echo "Flatpak 1.16.0";;
  "list --app --columns=application,name,version"*) [ -e "$HOME/gone" ] || printf 'Application ID\tName\norg.gimp.GIMP\tGIMP\t2.10\tuser\t300 MB\tflathub\norg.a.Zed\t\t1\tsystem\t1 GB\tflathub\nbad\tx\norg.b.One  Two words  3\n';;
  "list --app"*) [ -n "$LIST_FAILS" ] && exit 1; printf 'org.x.Zoo\tzoo\tflathub\norg.gimp.GIMP\tGIMP\nbad id\tx\norg.x.Zoo\tzoo\tother\norg.no.Name\t\tbeta\n';;
  "uninstall "*"--unused"*) ;;
  uninstall*) echo "Error:  it is in use" >&2; [ -n "$KEEPS" ] && exit 1; touch "$HOME/gone";;
  "info -M"*) [ -n "$NOT_THERE" ] && exit 1; printf '[Application]\nshared=x\n[Context]\nshared=network;ipc;\nsockets=x11;wayland;!pulseaudio;\nfilesystems=xdg-download:ro;!home;\ndevices=dri;\nfeatures=bluetooth;devel;\n';;
  "override --user --show"*) printf '[Context]\nsockets=!x11;\nfilesystems=home:rw;host;\nfeatures=!bluetooth;\n';;
  override*) [ -n "$SAYS_NO" ] && { echo "$SAYS_NO" >&2; exit 1; }; :;;
esac
'''
TOOLS = {'flatpak': FLATPAK, 'systemctl': '#!/bin/sh\necho "systemctl $*" >> "$HOME/asked"\n'}


class Flatpak(Pair):
    program = 'hearth-flatpak'
    fuzzy = ((r'"time": \d+', '"time": 1'),)

    def test_status(self):
        for files in ({}, {'.local/share/flatpak/repo/objects/x': '', '.cache/x': ''}):
            for env in ({}, {'USER_REMOTES': 'flathub'}):
                self.same('status', files=files, env=env, tools=TOOLS, check=lambda r: self.assertTrue(self.json(r)['systemRemote']))

        def closed(home):
            os.makedirs(home + '/.local/share/flatpak/repo')
            os.chmod(home + '/.local/share/flatpak/repo', 0o500)
            os.makedirs(home + '/.cache')
            os.chmod(home + '/.cache', 0o500)
        self.same('status', tools=TOOLS, setup=closed)

    def test_installed_and_remove(self):
        self.same('installed', tools=TOOLS, check=lambda r: self.assertEqual(len(self.json(r)['apps']), 3))
        data = {'.var/app/org.gimp.GIMP/config/x': 'x', '.var/app/org.other.App/x': 'x'}
        for a in (['org.gimp.GIMP'], ['org.gimp.GIMP', '--delete-data'], ['org.a.Zed'], ['org.not.There'], ['--system'], ['../../x.y.z'], ['a.b'], ['org.gimp.GIMP', '--all'], []):
            for env in ({}, {'KEEPS': '1'}):
                r = self.same('remove', *a, files=data, env=env, tools=TOOLS)
                self.assertIn('.var/app/org.other.App/x', r['files'])
        self.assertIn('progress: 100 Removed', self.same('remove', 'org.gimp.GIMP', tools=TOOLS)['out'])

    def test_wrong_use_and_no_bazaar(self):
        for a in ([], ['nope'], ['status', 'x'], ['open-bazaar']):
            self.same(*a, tools=TOOLS)


class Perms(Pair):
    program = 'hearth-flatpak-perms'

    def test_all(self):
        self.same('list', tools=TOOLS, check=lambda r: self.assertEqual([a['id'] for a in self.json(r)['apps']], ['org.gimp.GIMP', 'org.no.Name', 'org.x.Zoo']))
        self.same('list', tools=TOOLS, env={'LIST_FAILS': '1'})
        self.same('get', 'org.gimp.GIMP', tools=TOOLS, check=lambda r: self.assertEqual({p['key'] for p in self.json(r)['perms'] if p['changed']}, {'x11', 'home', 'host', 'bluetooth'}))
        self.same('get', 'org.gimp.GIMP', tools=TOOLS, env={'NOT_THERE': '1'})
        for key in ('network', 'pulseaudio', 'home', 'host', 'xdg-download', 'xdg-pictures', 'xdg-documents', 'devices', 'dri', 'bluetooth', 'wayland', 'x11', 'nope'):
            for v in ('on', 'off', 'x'):
                self.same('set', 'org.gimp.GIMP', key, v, tools=TOOLS)
        self.same('set', 'org.gimp.GIMP', 'home', 'on', tools=TOOLS, env={'SAYS_NO': 'no: ' + 'é' * 300})
        self.same('reset', 'org.gimp.GIMP', tools=TOOLS)
        for a in ([], ['get'], ['get', '--system'], ['set', 'x', 'home', 'on'], ['nope']):
            self.same(*a, tools=TOOLS)


class StoreUnits(Pair):
    program = 'hearth-store-units'

    def test_all(self):
        r = self.same('show', tools=TOOLS, check=lambda r: self.assertEqual(len(json.loads(r['out'])), 11))
        want = json.loads(r['out'])
        self.same('x', tools=TOOLS)
        r = self.same(tools=TOOLS, check=lambda r: self.assertEqual(len(self.json(r)['changed']), 11))
        self.assertNotIn(' start ', r['files']['asked'][2])
        # Already right: nothing is written, nothing is asked of systemd. One different: only that one.
        there = {'.config/systemd/user/%s.service.d/hearth-store.conf' % u: t for u, t in want.items()}
        self.same(files=there, tools=TOOLS, check=lambda r: self.assertNotIn('asked', r['files']))
        there['.config/systemd/user/hearth-vnc.service.d/hearth-store.conf'] = 'old'
        self.same(files=there, tools=TOOLS, check=lambda r: self.assertEqual(r['files']['asked'][2], 'systemctl --user daemon-reload\nsystemctl --user try-restart hearth-vnc.service\n'))
        self.same(files={'.config/systemd/user/hearth-vnc.service.d': 'a file in the way'}, tools=TOOLS, err=False)


if __name__ == '__main__':
    unittest.main()
