#!/usr/bin/env python3
"""Writes src/old/shapes.rs: each struct of windows, menus and dialogs as it is in a 64 and in a 32 bit program, and which message carries which.

    (the windows crate, got as tools/windows.py says)
    python3 -I tools/shapes.py windows-0.101.0 > src/old/shapes.rs

Read from Microsoft's own `windows` crate (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Only facts are taken. Which message carries
which struct is on each message's page on learn.microsoft.com: that's the two lists below."""
import os
import re
import sys

ROOT = os.path.join(sys.argv[1], 'src/Windows/Win32')
FILES = ['Foundation', 'UI/WindowsAndMessaging', 'UI/Controls', 'UI/Controls/Dialogs', 'UI/Controls/RichEdit', 'UI/Shell', 'UI/Input/KeyboardAndMouse', 'Graphics/Gdi', 'System/DataExchange', 'System/Registry', 'UI/Accessibility']
ALL = '\n'.join(open(os.path.join(ROOT, f, 'mod.rs'), encoding='utf-8').read() for f in FILES)

# Structs that functions take.
GIVEN = '''WNDCLASSW WNDCLASSEXW MSG PAINTSTRUCT MENUITEMINFOW MENUINFO TRACKMOUSEEVENT CURSORINFO FLASHWINFO GUITHREADINFO COMBOBOXINFO ICONINFO MSGBOXPARAMSW IMAGEINFO
LOGBRUSH BITMAP DIBSECTION GCP_RESULTSW POLYTEXTW OPENFILENAMEW BROWSEINFOW SHELLEXECUTEINFOW CWPSTRUCT CBT_CREATEWNDW CBTACTIVATESTRUCT HIGHCONTRASTW CREATESTRUCTW WINDOWPOS
IMAGELISTDRAWPARAMS SHFILEOPSTRUCTW SHFILEINFOW SHFILEINFOA NOTIFYICONDATAA NOTIFYICONDATAW UPDATELAYEREDWINDOWINFO'''.split()

# Messages with a struct behind lParam. (class or nothing: messages from WM_USER on mean something else in each kind of window)  N: as many of them as wParam says.
MESSAGES = '''
- CREATESTRUCTW WM_NCCREATE WM_CREATE
- WINDOWPOS WM_WINDOWPOSCHANGING WM_WINDOWPOSCHANGED
- DRAWITEMSTRUCT WM_DRAWITEM
- MEASUREITEMSTRUCT WM_MEASUREITEM
- DELETEITEMSTRUCT WM_DELETEITEM
- COMPAREITEMSTRUCT WM_COMPAREITEM
- COPYDATASTRUCT WM_COPYDATA
- HELPINFO WM_HELP
- MSG WM_GETDLGCODE
- MDINEXTMENU WM_NEXTMENU
- COMBOBOXINFO CB_GETCOMBOBOXINFO
- BUTTON_IMAGELIST BCM_SETIMAGELIST BCM_GETIMAGELIST
- BUTTON_SPLITINFO BCM_SETSPLITINFO BCM_GETSPLITINFO
- TVINSERTSTRUCTW TVM_INSERTITEMA TVM_INSERTITEMW
- TVITEMW TVM_GETITEMA TVM_GETITEMW TVM_SETITEMA TVM_SETITEMW
- TVHITTESTINFO TVM_HITTEST
- TVSORTCB TVM_SORTCHILDRENCB
- LVITEMW LVM_GETITEMA LVM_GETITEMW LVM_SETITEMA LVM_SETITEMW LVM_INSERTITEMA LVM_INSERTITEMW LVM_GETITEMTEXTA LVM_GETITEMTEXTW LVM_SETITEMTEXTA LVM_SETITEMTEXTW LVM_SETITEMSTATE
- LVCOLUMNW LVM_GETCOLUMNA LVM_GETCOLUMNW LVM_SETCOLUMNA LVM_SETCOLUMNW LVM_INSERTCOLUMNA LVM_INSERTCOLUMNW
- LVFINDINFOW LVM_FINDITEMA LVM_FINDITEMW
- LVTILEINFO LVM_SETTILEINFO LVM_GETTILEINFO
- LVSETINFOTIP LVM_SETINFOTIP
- LVBKIMAGEW LVM_SETBKIMAGEA LVM_SETBKIMAGEW LVM_GETBKIMAGEA LVM_GETBKIMAGEW
- LVGROUP LVM_INSERTGROUP LVM_SETGROUPINFO LVM_GETGROUPINFO
- TCITEMW TCM_GETITEMA TCM_GETITEMW TCM_SETITEMA TCM_SETITEMW TCM_INSERTITEMA TCM_INSERTITEMW
- HDITEMW HDM_GETITEMA HDM_GETITEMW HDM_SETITEMA HDM_SETITEMW HDM_INSERTITEMA HDM_INSERTITEMW
- HDLAYOUT HDM_LAYOUT
tooltips_class32 TTTOOLINFOW TTM_ADDTOOLA TTM_ADDTOOLW TTM_DELTOOLA TTM_DELTOOLW TTM_NEWTOOLRECTA TTM_NEWTOOLRECTW TTM_GETTOOLINFOA TTM_GETTOOLINFOW TTM_SETTOOLINFOA TTM_SETTOOLINFOW TTM_GETTEXTA TTM_GETTEXTW TTM_UPDATETIPTEXTA TTM_UPDATETIPTEXTW TTM_ENUMTOOLSA TTM_ENUMTOOLSW TTM_GETCURRENTTOOLA TTM_GETCURRENTTOOLW TTM_TRACKACTIVATE TTM_GETBUBBLESIZE
tooltips_class32 TTHITTESTINFOW TTM_HITTESTA TTM_HITTESTW
tooltips_class32 MSG TTM_RELAYEVENT
ToolbarWindow32 TBBUTTON N TB_ADDBUTTONSA TB_ADDBUTTONSW
ToolbarWindow32 TBBUTTON TB_INSERTBUTTONA TB_INSERTBUTTONW TB_GETBUTTON
ToolbarWindow32 TBBUTTONINFOW TB_GETBUTTONINFOA TB_GETBUTTONINFOW TB_SETBUTTONINFOA TB_SETBUTTONINFOW
ToolbarWindow32 TBADDBITMAP TB_ADDBITMAP
ToolbarWindow32 TBREPLACEBITMAP TB_REPLACEBITMAP
RichEdit20W EDITSTREAM EM_STREAMIN EM_STREAMOUT
RichEdit20W TEXTRANGEW EM_GETTEXTRANGE
RichEdit20W FINDTEXTEXW EM_FINDTEXTEXW
RichEdit20W FINDTEXTW EM_FINDTEXTW
ReBarWindow32 REBARBANDINFOW RB_INSERTBANDA RB_INSERTBANDW RB_SETBANDINFOA RB_SETBANDINFOW RB_GETBANDINFOA RB_GETBANDINFOW
ReBarWindow32 REBARINFO RB_GETBARINFO RB_SETBARINFO
SysMonthCal32 MCGRIDINFO MCM_GETCALENDARGRIDINFO
SysDateTimePick32 DATETIMEPICKERINFO DTM_GETDATETIMEPICKERINFO
'''
# WM_NOTIFY: what comes with each code. (one that isn't here has only the beginning that all have)
NOTICES = '''
NMTREEVIEWW TVN_SELCHANGINGA TVN_SELCHANGINGW TVN_SELCHANGEDA TVN_SELCHANGEDW TVN_ITEMEXPANDINGA TVN_ITEMEXPANDINGW TVN_ITEMEXPANDEDA TVN_ITEMEXPANDEDW TVN_DELETEITEMA TVN_DELETEITEMW TVN_BEGINDRAGA TVN_BEGINDRAGW TVN_BEGINRDRAGA TVN_BEGINRDRAGW
NMTVDISPINFOW TVN_GETDISPINFOA TVN_GETDISPINFOW TVN_SETDISPINFOA TVN_SETDISPINFOW TVN_BEGINLABELEDITA TVN_BEGINLABELEDITW TVN_ENDLABELEDITA TVN_ENDLABELEDITW
NMTVKEYDOWN TVN_KEYDOWN
SELCHANGE EN_SELCHANGE
NMTVGETINFOTIPW TVN_GETINFOTIPA TVN_GETINFOTIPW
NMTTDISPINFOA TTN_GETDISPINFOA
NMTTDISPINFOW TTN_GETDISPINFOW
NMLISTVIEW LVN_ITEMCHANGING LVN_ITEMCHANGED LVN_INSERTITEM LVN_DELETEITEM LVN_DELETEALLITEMS LVN_COLUMNCLICK LVN_BEGINDRAG LVN_BEGINRDRAG
NMITEMACTIVATE LVN_ITEMACTIVATE
NMLVDISPINFOW LVN_GETDISPINFOA LVN_GETDISPINFOW LVN_SETDISPINFOA LVN_SETDISPINFOW LVN_BEGINLABELEDITA LVN_BEGINLABELEDITW LVN_ENDLABELEDITA LVN_ENDLABELEDITW
NMLVKEYDOWN LVN_KEYDOWN
NMLVFINDITEMW LVN_ODFINDITEMA LVN_ODFINDITEMW
NMLVCACHEHINT LVN_ODCACHEHINT
NMLVODSTATECHANGE LVN_ODSTATECHANGED
NMLVGETINFOTIPW LVN_GETINFOTIPA LVN_GETINFOTIPW
NMHEADERW HDN_ITEMCHANGINGA HDN_ITEMCHANGINGW HDN_ITEMCHANGEDA HDN_ITEMCHANGEDW HDN_ITEMCLICKA HDN_ITEMCLICKW HDN_ITEMDBLCLICKA HDN_ITEMDBLCLICKW HDN_DIVIDERDBLCLICKA HDN_DIVIDERDBLCLICKW HDN_BEGINTRACKA HDN_BEGINTRACKW HDN_ENDTRACKA HDN_ENDTRACKW HDN_TRACKA HDN_TRACKW HDN_BEGINDRAG HDN_ENDDRAG
NMUPDOWN UDN_DELTAPOS
NMTCKEYDOWN TCN_KEYDOWN
NMTOOLBARW TBN_GETBUTTONINFOA TBN_GETBUTTONINFOW TBN_QUERYINSERT TBN_QUERYDELETE TBN_DROPDOWN
NMTBGETINFOTIPW TBN_GETINFOTIPA TBN_GETINFOTIPW
NMTBDISPINFOW TBN_GETDISPINFOW TBN_GETDISPINFOA
NMTBHOTITEM TBN_HOTITEMCHANGE
NMREBARCHILDSIZE RBN_CHILDSIZE
NMREBARCHEVRON RBN_CHEVRONPUSHED
NMREBAR RBN_BEGINDRAG RBN_ENDDRAG RBN_DELETINGBAND RBN_DELETEDBAND
NMRBAUTOSIZE RBN_AUTOSIZE
NMTRBTHUMBPOSCHANGING TRBN_THUMBPOSCHANGING
NMSELCHANGE MCN_SELCHANGE MCN_SELECT
NMDAYSTATE MCN_GETDAYSTATE
NMVIEWCHANGE MCN_VIEWCHANGE
NMDATETIMECHANGE DTN_DATETIMECHANGE
NMDATETIMEFORMATW DTN_FORMATA DTN_FORMATW
NMDATETIMEFORMATQUERYW DTN_FORMATQUERYA DTN_FORMATQUERYW
NMDATETIMESTRINGW DTN_USERSTRINGA DTN_USERSTRINGW
NMDATETIMEWMKEYDOWNW DTN_WMKEYDOWNA DTN_WMKEYDOWNW
NMIPADDRESS IPN_FIELDCHANGED
PSHNOTIFY PSN_SETACTIVE PSN_KILLACTIVE PSN_APPLY PSN_RESET PSN_HELP PSN_WIZBACK PSN_WIZNEXT PSN_WIZFINISH PSN_QUERYCANCEL
'''
# ones whose struct depends on who tells: of a tree, a list, a row of buttons, or anything else
BY_WHO = '''
NM_CUSTOMDRAW SysTreeView32 NMTVCUSTOMDRAW SysListView32 NMLVCUSTOMDRAW ToolbarWindow32 NMTBCUSTOMDRAW tooltips_class32 NMTTCUSTOMDRAW - NMCUSTOMDRAW
NM_CLICK SysLink NMLINK SysListView32 NMITEMACTIVATE msctls_statusbar32 NMMOUSE ToolbarWindow32 NMMOUSE
NM_RETURN SysLink NMLINK
NM_DBLCLK SysListView32 NMITEMACTIVATE msctls_statusbar32 NMMOUSE ToolbarWindow32 NMMOUSE
NM_RCLICK SysListView32 NMITEMACTIVATE msctls_statusbar32 NMMOUSE ToolbarWindow32 NMMOUSE
NM_RDBLCLK SysListView32 NMITEMACTIVATE msctls_statusbar32 NMMOUSE ToolbarWindow32 NMMOUSE
'''
LONG, CALL = 0xfffe, 0xffff
PLAIN = {'u8': 1, 'i8': 1, 'CHAR': 1, 'u16': 2, 'i16': 2, 'u32': 4, 'i32': 4, 'f32': 4, 'BOOL': 4, 'HRESULT': 4, 'u64': 8, 'i64': 8, 'f64': 8}


def last(t):
    return t.strip().split('::')[-1].rstrip('>')


def definition(n, long):
    """A struct as it is for that kind of processor."""
    for m in re.finditer(r'((?:#\[[^\n]*\]\n)*)pub (struct|union) %s \{\n(.*?)\n\}' % re.escape(n), ALL, re.S):
        if 'target_arch' in m.group(1) and ('"x86"' in m.group(1)) != (long == 4):
            continue
        return m


def flat(t, long):
    """(how long, how it's lined up, its parts: where and what) of a type."""
    t = t.strip()
    if 'unsafe extern' in t:
        return long, long, [(0, CALL)]
    if t.startswith(('*', 'core::mem::ManuallyDrop')):
        return long, long, [(0, LONG)]
    m = re.fullmatch(r'\[(.+); (\d+)\]', t)
    if m:
        s, a, p = flat(m.group(1), long)
        return s * int(m.group(2)), a, [(i * s + o, k) for i in range(int(m.group(2))) for o, k in p]
    n = last(t)
    if n in ('usize', 'isize', 'PCWSTR', 'PWSTR', 'PCSTR', 'PSTR'):
        return long, long, [(0, LONG)]
    if n in PLAIN:
        return PLAIN[n], PLAIN[n], [(0, PLAIN[n])]
    if n == 'GUID':
        return 16, 4, [(0, 16)]
    m = re.search(r'pub struct %s\(\s*pub (.+?),?\s*\);' % re.escape(n), ALL)
    if m:
        return flat(m.group(1), long)
    m = re.search(r'pub type %s = (.+?);' % re.escape(n), ALL, re.S)
    if m:
        return flat(re.sub(r'\s+', ' ', m.group(1)), long)
    m = definition(n, long)
    if not m:
        raise SystemExit('what is ' + t)
    packed = re.search(r'packed\((\d+)\)', m.group(1))
    most, at, big, out = int(packed.group(1)) if packed else 99, 0, 1, []
    fields = re.findall(r'^\s*pub (?:r#)?(\w+): (.+?),$', m.group(3), re.M)
    # (of things in the same place, the last: every one of them that we meet begins the same, and TVINSERTSTRUCT's first is longer than most programs have)
    for f, t in fields if m.group(2) == 'struct' else fields[-1:]:
        s, a, p = flat(t, long)
        a = min(a, most)
        big = max(big, a)
        at = -(-at // a) * a
        out += [(at + o, k) for o, k in p]
        at += s
    return -(-at // big) * big, big, out


def shape(n):
    a, _, p = flat(n, 8)
    b, _, q = flat(n, 4)
    parts = []
    # (one has more filling at some place than the other)
    while len(p) != len(q):
        i = next((i for i in range(min(len(p), len(q))) if p[i][1] != q[i][1]), None)
        longer = p if len(p) > len(q) else q
        if i is None or longer[i][1] != 1:
            raise SystemExit('%s has other parts in 32 bit' % n)
        del longer[i]
    for (x, k), (y, l) in zip(p, q):
        if k != l:
            raise SystemExit('%s has another part at %d' % (n, x))
        if parts and k < LONG and parts[-1][2] < LONG and parts[-1][0] + parts[-1][2] == x and parts[-1][1] + parts[-1][2] == y:
            parts[-1][2] += k
        else:
            parts.append([x, y, k])
    return a, b, parts


def number(c):
    m = re.search(r'pub const %s: \w+ = (-?\w+?)(?:u32|i32)?;' % c, ALL)
    if not m:
        raise SystemExit('no number of ' + c)
    return int(m.group(1), 0) & 0xffffffff


print('''//! Structs as they are in a 64 and in a 32 bit program, and which message carries which. Written by tools/shapes.py from Microsoft's own `windows` crate
//! 0.101.0 (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Don't change it by hand.
#![allow(dead_code)]

use super::user::Shape;

// (a part: where it is in 64 bit, where in 32, and how many bytes; 0xfffe is an address or a number as long as one, 0xffff a function of the program's)''')
need = list(GIVEN)
rows, notices, who = [], [], []
for l in MESSAGES.strip().split('\n'):
    c, s, *m = l.split()
    many = m[0] == 'N'
    rows.append((c, s, many, [number(x) for x in m[many:]]))
    need.append(s)
for l in NOTICES.strip().split('\n'):
    s, *m = l.split()
    notices.append((s, [number(x) for x in m]))
    need.append(s)
for l in BY_WHO.strip().split('\n'):
    c, *m = l.split()
    for k, s in zip(m[::2], m[1::2]):
        who.append((number(c), k, s))
        need.append(s)
need.append('NMHDR')
for n in dict.fromkeys(need):
    a, b, p = shape(n)
    print('pub static %s: Shape = Shape { name: "%s", long: %d, short: %d, parts: &[%s] };' % (n, n, a, b, ', '.join('(%d, %d, %s)' % (x, y, hex(k) if k >= LONG else k) for x, y, k in p)))
print('\n/// What a message has behind lParam in a window of that kind, and whether there are as many as wParam says.')
print('pub fn carried(m: u32, class: &str) -> Option<(&\'static Shape, bool)> {\n    Some(match (m, class) {')
for c, s, many, m in rows:
    print('        (%s, %s) => (&%s, %s),' % (' | '.join(map(hex, m)), '_' if c == '-' else '"%s"' % c, s, str(many).lower()))
print('        _ => return None,\n    })\n}')
print('\n/// What comes with a notice (WM_NOTIFY): by its code, and by which kind of window tells.')
print('pub fn noticed(code: u32, who: &str) -> &\'static Shape {\n    match (code, who) {')
for c, k, s in who:
    print('        (%s, %s) => &%s,' % (hex(c), '_' if k == '-' else '"%s"' % k, s))
for s, m in notices:
    print('        (%s, _) => &%s,' % (' | '.join(map(hex, dict.fromkeys(m))), s))
print('        _ => &NMHDR,\n    }\n}')
