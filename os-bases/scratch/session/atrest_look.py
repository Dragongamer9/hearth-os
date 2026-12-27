"""Run in the virtual PC, as root: what each program holds in memory and how busy it is, over a minute (atrest.py, same_numbers.py)."""
LOOK = r'''
import os, time
def procs():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            s = open(f'/proc/{p}/stat').read(); f = s[s.rindex(')') + 2:].split()
            cmd = open(f'/proc/{p}/cmdline').read().replace('\0', ' ').strip()
            r[int(p)] = (cmd or s[s.index('('):s.rindex(')') + 1], (int(f[11]) + int(f[12])) / os.sysconf('SC_CLK_TCK'), s)
        except OSError: pass
    return r
a = procs(); t = time.time(); ca = open('/proc/stat').readline().split()[1:9]
time.sleep(60)
b = procs(); d = time.time() - t; cb = open('/proc/stat').readline().split()[1:9]
rows = []
for p, (cmd, cpu, s) in b.items():
    try: m = {l.split(':')[0]: int(l.split()[1]) for l in open(f'/proc/{p}/smaps_rollup') if ':' in l and 'kB' in l}
    except OSError: continue
    own = m.get('Private_Clean', 0) + m.get('Private_Dirty', 0)
    rows.append((m.get('Pss', 0) // 1024, own // 1024, m.get('Pss_Anon', 0) // 1024, 100 * (cpu - a[p][1]) / d if p in a else 0.0, p, cmd))
busiest = sorted(((100 * (cpu - (a[p][1] if p in a else 0)) / d, p, cmd) for p, (cmd, cpu, s) in b.items()), reverse=True)
rows = [r for r in rows if not r[5].startswith('(')]
rows.sort(reverse=True)
print('  MB   own  anon   CPU%   pid  program')
for r in rows[:45]: print('%4d  %4d  %4d  %5.1f  %4d  %s' % (r[0], r[1], r[2], r[3], r[4], r[5][:130]))
print('all programs: %d MB in %d of them' % (sum(r[0] for r in rows), len(rows)))
new = [c[0][:80] for p, c in b.items() if p not in a]
print('started in that minute and still there: %s' % new)
m = {l.split(':')[0]: int(l.split()[1]) // 1024 for l in open('/proc/meminfo')}
print('meminfo ' + ' '.join('%s=%d' % (k, m[k]) for k in ('MemTotal', 'MemFree', 'MemAvailable', 'Cached', 'Shmem', 'AnonPages', 'Slab', 'SUnreclaim', 'PageTables', 'KernelStack')))
# In use the way Task Manager counts it (hearth-memory's in_use): not what's kept free. "Available" leaves out what the kernel keeps free as well,
# and Hearth's memory settings have it keep much more: that isn't used by anything.
print('USED %d' % (m['MemTotal'] - m['MemFree'] - max(0, m['Cached'] + m['Buffers'] + m['SReclaimable'] - m['Shmem'])))
print('NOT-AVAILABLE %d' % (m['MemTotal'] - m['MemAvailable']))
vm = lambda k: open('/proc/sys/vm/' + k).read().strip()
print('kept free by the kernel: min_free_kbytes %s, watermark_scale_factor %s; ' % (vm('min_free_kbytes'), vm('watermark_scale_factor')) + ' '.join('%s=%d' % (k, m.get(k, 0)) for k in ('Buffers', 'SReclaimable', 'SwapTotal', 'SwapFree', 'Zswap', 'VmallocUsed', 'Percpu', 'Hugetlb')))
busy = [int(y) - int(x) for x, y in zip(ca, cb)]
print('BUSIEST ' + '; '.join('%.2f %s' % (c, cmd[:70]) for c, p, cmd in busiest[:12] if c > 0))
print('BUSY-BY user %.2f, nice %.2f, system %.2f, irq %.2f, softirq %.2f, steal %.2f; %d programs came and went, %d new' % (*(100 * busy[i] / os.sysconf('SC_CLK_TCK') / d for i in (0, 1, 2, 5, 6, 7)), len([p for p in a if p not in b]), len([p for p in b if p not in a])))
print('BUSY %.1f' % (100 * (sum(busy) - busy[3] - busy[4]) / os.sysconf('SC_CLK_TCK') / d))
'''
