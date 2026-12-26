"""Routines (hosts/linux/desktop/shell/rise-routines.js, Routines.qml, RoutinesWindow.qml): when they start and end, what a
sentence becomes, and that nothing runs or changes by itself unless the person made it (red flag 9)."""
import json
import pathlib
import subprocess
import unittest

SH = pathlib.Path(__file__).resolve().parents[1] / 'desktop/shell'
ENV = '''const env={apps:[{id:"hearth-player",name:"Hearth Music"},{id:"hearth-files",name:"Hearth Files"},{id:"steam",name:"Steam"}],rooms:[{id:"n",name:"Night"}],wifi:"Den"};'''


def js(code):
    src = (SH / 'rise-routines.js').read_text().replace('.pragma library', '')
    r = subprocess.run(['node', '-e', src + ENV + code], capture_output=True, text=True, timeout=60)
    if r.returncode:
        raise AssertionError(r.stderr[-800:])
    return json.loads(r.stdout)


def say(text):
    return js('console.log(JSON.stringify(parse(%s,env)))' % json.dumps(text))


class Routines(unittest.TestCase):
    def test_a_sentence_becomes_a_routine(self):
        for text, when, then in [
            ('When I plug in my controller, open Game Mode', {'k': 'controller'}, [{'k': 'game'}]),
            ('When my headphones connect, volume 45% and open Music', {'k': 'headphones'}, [{'k': 'volume', 'v': 45}, {'k': 'open', 'v': 'hearth-player'}]),
            ('When the battery is under 20%, turn on battery saver, screen at 40%', {'k': 'battery', 'v': 20}, [{'k': 'power', 'v': 'power-saver'}, {'k': 'bright', 'v': 40}]),
            ('When a game starts, quiet on, full speed, keyboard lights red', {'k': 'game'}, [{'k': 'quiet', 'v': True}, {'k': 'power', 'v': 'performance'}, {'k': 'lights', 'v': '#ff3b30'}]),
            ('When my phone leaves, lock after 2 minutes', {'k': 'phone'}, [{'k': 'wait', 'v': 2}, {'k': 'lock'}]),
            ('At 10:30 PM, go to Night and dim the screen', {'k': 'time', 'v': '22:30', 'days': []}, [{'k': 'room', 'v': 'n'}, {'k': 'bright', 'v': 30}]),
            ('Every weekday at 6 am, dark mode off', {'k': 'time', 'v': '06:00', 'days': [1, 2, 3, 4, 5]}, [{'k': 'dark', 'v': False}]),
            ('When the 3D print finishes, tell my phone', {'k': 'print'}, [{'k': 'phone', 'v': 'A 3D print finishes'}]),
            ('When the charger is unplugged, brightness 50, wait for Wi-Fi, then back up my saves', {'k': 'unplugged'}, [{'k': 'bright', 'v': 50}, {'k': 'waitwifi'}, {'k': 'saves'}]),
            ('When Steam opens, do not disturb', {'k': 'app', 'v': 'steam'}, [{'k': 'quiet', 'v': True}]),
            ('When I get home, volume 60', {'k': 'wifi', 'v': 'Den'}, [{'k': 'volume', 'v': 60}]),
            ('Turn on night light at 9pm', {'k': 'time', 'v': '21:00', 'days': []}, [{'k': 'night', 'v': True}])]:
            r = say(text).get('r')
            self.assertIsNotNone(r, text)
            self.assertEqual((r['when'], r['then']), (when, then), text)

    def test_what_it_cannot_do_is_said_and_never_guessed(self):
        for text in ['', 'Make coffee', 'When the moon is full, dim the screen', 'When a game starts, make coffee', 'When my phone rings, lock']:
            self.assertTrue(say(text).get('say'), text)

    def test_it_starts_and_ends_with_what_happens(self):
        base = '{battery:50,plugged:false,headphones:false,controller:false,game:false,apps:["steam"],wifi:"Den",phone:true}'
        r = js('''const n=%s,a=(w,o)=>active(w,Object.assign({},n,o||{}));console.log(JSON.stringify([a({k:"unplugged"}),a({k:"unplugged"},{battery:-1}),a({k:"battery",v:20}),
a({k:"battery",v:20},{battery:19}),a({k:"battery",v:20},{battery:19,plugged:true}),a({k:"app",v:"Steam"}),a({k:"phone"}),a({k:"phone"},{phone:null}),a({k:"wifi",v:"Den"}),a({k:"wifi",v:"Den"},{wifi:null}),a({k:"later"})]))''' % base)
        self.assertEqual(r, [True, None, False, True, False, True, False, None, True, None, None])

    def test_times(self):
        r = js('''const f=new Date(2026,11,26,22,30,0);const t=(w,a)=>{const d=next(w,a||f);return d&&[d.getMonth()+1,d.getDate(),d.getHours(),d.getMinutes()]};
console.log(JSON.stringify([t({v:"22:30"}),t({v:"22:31"}),t({v:"06:00",days:[1]}),t({v:"nope"}),foot({on:true,when:{k:"time",v:"23:00"}},0,false,f),
foot({on:true,when:{k:"game"}},new Date(2026,11,25,23,20).getTime(),false,f),foot({on:false,when:{k:"game"}},0,false,f),foot({on:true,when:{k:"game"}},0,false,f)]))''')
        self.assertEqual(r, [[12, 27, 22, 30], [12, 26, 22, 31], [12, 28, 6, 0], None, 'Next: tonight', 'Last: yesterday, 11:20 PM', 'Off', "Hasn't run yet"])

    def test_the_words_on_the_cards(self):
        r = js('''const n={app:id=>env.apps.find(a=>a.id===id).name.replace("Hearth ",""),room:()=>"Night"};console.log(JSON.stringify([
thenText({then:[{k:"power",v:"power-saver"},{k:"bright",v:40}]},n),thenText({then:[{k:"wait",v:2},{k:"lock"}]},n),thenText({then:[{k:"volume",v:45},{k:"open",v:"hearth-player"}]},n),whenText({k:"battery",v:20}),whenText({k:"time",v:"22:30"})]))''')
        self.assertEqual(r, ['Battery saver, screen at 40%', 'Lock after 2 minutes', 'Volume 45%, open Music', 'Battery under 20%', '10:30 PM'])

    def test_every_idea_is_whole_and_every_icon_is_there(self):
        self.assertEqual(js('console.log(JSON.stringify(IDEAS.map(i=>lacks(i)).filter(x=>x)))'), [])
        src = (SH / 'icon-data.js').read_text().replace('.pragma library', '')
        r = subprocess.run(['node', '-e', src + 'console.log(JSON.stringify(Object.keys(icons)))'], capture_output=True, text=True, timeout=60)
        icons = set(json.loads(r.stdout))
        self.assertEqual([i for i in js('console.log(JSON.stringify(WHENS.concat(STEPS).map(x=>x.icon)))') if i not in icons], [])

    def test_a_routine_from_a_newer_mantel_is_kept_and_never_runs(self):
        r = js('const l=clean([{id:"a",when:{k:"future"},then:[]},{id:"a",when:{k:"game"},then:[]},null,7,{id:"b"}]);console.log(JSON.stringify([l.length,lacks(l[0])!=="",active(l[0].when,{})]))')
        self.assertEqual(r, [1, True, None])


if __name__ == '__main__':
    unittest.main()
