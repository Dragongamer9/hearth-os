#!/usr/bin/env python3
"""Valve's list of controllers (60-steam-input.rules, in Steam's launcher) against Hearth's (games/60-hearth-controllers.rules): every
one Valve lets Steam use has to be in Hearth's too, by maker and product, over USB and Bluetooth. The ones left out on purpose are
named here with the reason.   pads.py VALVES HEARTHS"""
import fnmatch
import re
import sys

# KERNELS=="*28DE:*" and the like: (bus or *, maker, product or *)
LEFT_OUT = {}


def rules(path):
    """{(how, maker, product)}: how is usb (ATTRS{idVendor}) or the bus number of KERNELS=="0005:054C:0CE6.*"."""
    text = re.sub(r'\\\n', '', open(path, encoding='utf-8').read())
    out = set()
    for line in text.split('\n'):
        if line.startswith('#') or 'hidraw' not in line or 'uaccess' not in line:
            continue
        v = re.search(r'ATTRS\{idVendor\}=="([^"]*)"', line)
        p = re.search(r'ATTRS\{idProduct\}=="([^"]*)"', line)
        if v:
            for maker in v.group(1).split('|'):
                for product in (p.group(1).split('|') if p else ['*']):
                    out.add(('usb', maker.lower(), product.lower()))
        k = re.search(r'KERNELS=="([^"]*)"', line)
        for one in k.group(1).split('|') if k else []:
            m = re.match(r'(\*|[0-9A-Fa-f*]{1,4}):?([0-9A-Fa-f]{4}):([0-9A-Fa-f]{4}|\*|[0-9A-Fa-f]{1,3}(?=[\[*]))', one)
            if m:
                bus = m.group(1).strip(':')
                rest = one[m.end():]
                last = re.match(r'\[([0-9A-Fa-f]+)\]', rest)          # ("200[67]": 2006 and 2007)
                for product in [m.group(3) + x for x in last.group(1)] if last else [m.group(3)]:
                    out.add((bus if bus and bus != '*' else '*', m.group(2).lower(), product.lower()))
    return out


def covered(want, have):
    how, maker, product = want
    if how == '*':      # ("*054C:0268*": however it's connected)
        return covered(('usb', maker, product), have) and covered(('0005', maker, product), have)
    for h, m, p in have:
        if m == maker and (fnmatch.fnmatch(product, p) or p == '*') and (h == how or h == '*'):
            return True
    return False


def main():
    valve, hearth = rules(sys.argv[1]), rules(sys.argv[2])
    lost = sorted(w for w in valve if not covered(w, hearth) and w not in LEFT_OUT)
    print("Valve's rules name %d controllers, Hearth's %d; not in Hearth's: %s" % (len(valve), len(hearth), ' '.join(':'.join(x) for x in lost) or 'none'))
    if len(valve) < 20:
        print("WRONG: Valve's list couldn't be read")
        sys.exit(1)
    sys.exit(1 if lost else 0)


if __name__ == '__main__':
    main()
