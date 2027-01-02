#!/usr/bin/env python3
"""Writes src/facts.rs: the numbers, ids, order of functions and layouts of Windows' interfaces that our sound, controllers and COM go by.

    curl -O https://static.crates.io/crates/windows/windows-0.101.0.crate
    sha256sum windows-0.101.0.crate   # fa86febe1d5f623619e56067e9c6f84c368cf94f9f36df738875a0dc5affd752
    tar xzf windows-0.101.0.crate
    python3 -I tools/windows.py windows-0.101.0 > src/facts.rs

Read from Microsoft's own `windows` crate (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Only facts are taken, no code of it, and it
isn't part of our program. What a program sees of ours is held against this by a test (com.rs): every function of every table, in its place, with what it takes."""
import os
import re
import sys

ROOT = os.path.join(sys.argv[1], 'src/Windows/Win32')
FILES = ['Foundation', 'Graphics/Direct3D', 'Devices/HumanInterfaceDevice', 'Devices/FunctionDiscovery', 'Media', 'Media/Audio', 'Media/Audio/DirectSound', 'Media/Audio/Endpoints', 'Media/Audio/XAudio2',
         'Media/KernelStreaming', 'Media/Multimedia', 'System/Com', 'System/Com/StructuredStorage', 'System/Variant', 'UI/Input/XboxController', 'UI/Shell/PropertiesSystem', '../Wdk/Graphics/Direct3D', 'Graphics/Gdi', 'UI/Controls']
TEXT = {f: open(os.path.join(ROOT, f, 'mod.rs'), encoding='utf-8').read() for f in FILES}
ALL = '\n'.join(TEXT.values())

INTERFACES = '''IClassFactory IMalloc IPropertyStore IMMDeviceEnumerator IMMDeviceCollection IMMDevice IMMEndpoint IMMNotificationClient IAudioClient IAudioClient2 IAudioClient3
IAudioRenderClient IAudioCaptureClient IAudioClock IAudioClock2 IAudioStreamVolume IChannelAudioVolume ISimpleAudioVolume IAudioEndpointVolume IAudioEndpointVolumeEx
IAudioEndpointVolumeCallback IAudioSessionControl IAudioSessionControl2 IAudioSessionEvents IAudioSessionManager IAudioSessionManager2 IAudioSessionEnumerator
IDirectSound IDirectSound8 IDirectSoundBuffer IDirectSoundBuffer8 IDirectSoundNotify IDirectSound3DBuffer IDirectSound3DListener IDirectSoundCapture IDirectSoundCaptureBuffer
IDirectSoundCaptureBuffer8 IXAudio2 IXAudio2Voice IXAudio2SourceVoice IXAudio2SubmixVoice IXAudio2MasteringVoice IXAudio2VoiceCallback IXAudio2EngineCallback IXAPO IXAPOParameters
IDirectInput8A IDirectInput8W IDirectInputDevice8A IDirectInputDevice8W'''.split()
# the ones of the program's that we call: where each function is in its list
CALLED = ['IMMNotificationClient', 'IAudioEndpointVolumeCallback', 'IAudioSessionEvents', 'IXAudio2VoiceCallback', 'IXAudio2EngineCallback', 'IXAPO', 'IXAPOParameters', 'IClassFactory']
STRUCTS = '''WAVEFORMATEX WAVEFORMATEXTENSIBLE WAVEHDR MMTIME WAVEOUTCAPSA WAVEOUTCAPSW WAVEINCAPSA WAVEINCAPSW MMIOINFO MMCKINFO JOYINFO JOYINFOEX JOYCAPSA JOYCAPSW TIMECAPS
AUDIO_VOLUME_NOTIFICATION_DATA AudioClientProperties DSBUFFERDESC DSCAPS DSBCAPS DSBPOSITIONNOTIFY DS3DBUFFER DS3DLISTENER DSCBUFFERDESC DSCCAPS DSCBCAPS
XAUDIO2_VOICE_DETAILS XAUDIO2_SEND_DESCRIPTOR XAUDIO2_VOICE_SENDS XAUDIO2_EFFECT_DESCRIPTOR XAUDIO2_EFFECT_CHAIN
DIDEVICEOBJECTINSTANCEA DIDEVICEOBJECTINSTANCEW DIDEVICEINSTANCEA DIDEVICEINSTANCEW DIDEVCAPS DIDEVCAPS_DX3 DIDEVICEOBJECTINSTANCE_DX3A DIDEVICEOBJECTINSTANCE_DX3W DIDEVICEINSTANCE_DX3A
DIDEVICEINSTANCE_DX3W DIDATAFORMAT DIOBJECTDATAFORMAT DIDEVICEOBJECTDATA DIPROPHEADER DIPROPDWORD DIPROPRANGE DIPROPPOINTER DIPROPSTRING
XINPUT_GAMEPAD XINPUT_STATE XINPUT_VIBRATION XINPUT_CAPABILITIES XINPUT_BATTERY_INFORMATION XINPUT_KEYSTROKE SAFEARRAYBOUND SAFEARRAY MULTI_QI D3DKMT_CREATEDCFROMMEMORY D3DKMT_DESTROYDCFROMMEMORY'''.split()
CONSTANTS = '''S_OK S_FALSE E_NOTIMPL E_NOINTERFACE E_POINTER E_FAIL E_INVALIDARG E_OUTOFMEMORY REGDB_E_CLASSNOTREG CLASS_E_NOAGGREGATION CO_E_CLASSSTRING CO_E_NOTINITIALIZED RPC_E_CHANGED_MODE
RPC_S_CALLPENDING CO_S_NOTALLINTERFACES CO_E_ERRORINDLL STG_E_ACCESSDENIED STG_E_INVALIDPARAMETER DISP_E_BADVARTYPE DISP_E_TYPEMISMATCH DISP_E_BADINDEX DISP_E_OVERFLOW DISP_E_ARRAYISLOCKED
AUDCLNT_E_NOT_INITIALIZED AUDCLNT_E_ALREADY_INITIALIZED AUDCLNT_E_WRONG_ENDPOINT_TYPE AUDCLNT_E_DEVICE_INVALIDATED AUDCLNT_E_NOT_STOPPED AUDCLNT_E_BUFFER_TOO_LARGE
AUDCLNT_E_OUT_OF_ORDER AUDCLNT_E_UNSUPPORTED_FORMAT AUDCLNT_E_INVALID_SIZE AUDCLNT_E_BUFFER_OPERATION_PENDING AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED
AUDCLNT_E_EVENTHANDLE_NOT_EXPECTED AUDCLNT_E_EVENTHANDLE_NOT_SET AUDCLNT_E_INVALID_DEVICE_PERIOD AUDCLNT_E_ENDPOINT_OFFLOAD_NOT_CAPABLE AUDCLNT_S_BUFFER_EMPTY
AUDCLNT_STREAMFLAGS_LOOPBACK AUDCLNT_STREAMFLAGS_EVENTCALLBACK AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY AUDCLNT_BUFFERFLAGS_SILENT AUDIOCLOCK_CHARACTERISTIC_FIXED_FREQ
DEVICE_STATE_ACTIVE DEVICE_STATE_NOTPRESENT MMDeviceEnumerator PKEY_AudioEndpoint_FormFactor PKEY_AudioEndpoint_GUID PKEY_AudioEngine_DeviceFormat PKEY_Device_FriendlyName
PKEY_Device_DeviceDesc PKEY_DeviceInterface_FriendlyName Speakers Headphones Microphone Headset DigitalAudioDisplayDevice AudioSessionStateActive
MMSYSERR_ERROR MMSYSERR_BADDEVICEID MMSYSERR_ALLOCATED MMSYSERR_INVALHANDLE MMSYSERR_NODRIVER MMSYSERR_NOMEM MMSYSERR_NOTSUPPORTED MMSYSERR_INVALFLAG MMSYSERR_INVALPARAM WAVERR_BADFORMAT
WAVERR_STILLPLAYING WAVERR_UNPREPARED WHDR_DONE WHDR_PREPARED WHDR_BEGINLOOP WHDR_ENDLOOP WHDR_INQUEUE MM_WOM_OPEN MM_WOM_CLOSE MM_WOM_DONE MM_WIM_OPEN MM_WIM_CLOSE MM_WIM_DATA
CALLBACK_WINDOW CALLBACK_THREAD CALLBACK_FUNCTION CALLBACK_EVENT WAVE_FORMAT_QUERY TIME_MS TIME_SAMPLES TIME_BYTES WAVECAPS_VOLUME WAVECAPS_LRVOLUME WAVECAPS_SAMPLEACCURATE
SND_ASYNC SND_NODEFAULT SND_MEMORY SND_LOOP SND_NOSTOP SND_PURGE SND_ALIAS SND_RESOURCE SND_FILENAME TIME_PERIODIC TIME_CALLBACK_EVENT_SET TIME_CALLBACK_EVENT_PULSE TIMERR_NOCANDO
MMIO_FINDCHUNK MMIO_FINDRIFF MMIO_FINDLIST MMIO_TOUPPER MMIO_WRITE MMIO_READWRITE MMIO_CREATE MMIOERR_FILENOTFOUND MMIOERR_CHUNKNOTFOUND MMIOERR_CANNOTWRITE
JOYERR_NOERROR JOYERR_PARMS JOYERR_NOCANDO JOYERR_UNPLUGGED JOY_RETURNX JOY_RETURNY JOY_RETURNZ JOY_RETURNR JOY_RETURNU JOY_RETURNV JOY_RETURNPOV JOY_RETURNPOVCTS JOY_RETURNBUTTONS
JOY_RETURNRAWDATA JOYCAPS_HASZ JOYCAPS_HASR JOYCAPS_HASU JOYCAPS_HASV JOYCAPS_HASPOV JOYCAPS_POV4DIR JOYCAPS_POVCTS
CLSID_DirectSound CLSID_DirectSound8 CLSID_DirectSoundCapture CLSID_DirectSoundCapture8 DSDEVID_DefaultPlayback DSDEVID_DefaultCapture
DSBCAPS_PRIMARYBUFFER DSBCAPS_STATIC DSBCAPS_LOCHARDWARE DSBCAPS_LOCSOFTWARE DSBCAPS_CTRL3D DSBCAPS_CTRLFREQUENCY DSBCAPS_CTRLPAN DSBCAPS_CTRLVOLUME DSBCAPS_CTRLPOSITIONNOTIFY DSBCAPS_CTRLFX
DSBCAPS_MUTE3DATMAXDISTANCE DSBSTATUS_PLAYING DSBSTATUS_LOOPING DSBPLAY_LOOPING DSBLOCK_FROMWRITECURSOR DSBLOCK_ENTIREBUFFER DSBPN_OFFSETSTOP DS3DMODE_NORMAL DS3DMODE_HEADRELATIVE DS3DMODE_DISABLE
DSCBLOCK_ENTIREBUFFER DSCBSTART_LOOPING DSCBSTATUS_CAPTURING DSCBSTATUS_LOOPING DSBFREQUENCY_MIN DSBFREQUENCY_MAX DSBPAN_LEFT DSBPAN_RIGHT DSBVOLUME_MIN DSBVOLUME_MAX
XAUDIO2_E_INVALID_CALL XAUDIO2_E_XAPO_CREATION_FAILED
CLSID_DirectInput8 GUID_SysMouse GUID_SysKeyboard GUID_XAxis GUID_YAxis GUID_ZAxis GUID_RxAxis GUID_RyAxis GUID_RzAxis GUID_Slider GUID_Button GUID_Key GUID_POV
DIDFT_RELAXIS DIDFT_ABSAXIS DIDFT_PSHBUTTON DIDFT_POV DIDFT_ANYINSTANCE DIDF_RELAXIS DIDOI_ASPECTPOSITION DIPH_DEVICE DIPH_BYOFFSET DIPH_BYID DIGDD_PEEK DIDC_ATTACHED DIEDFL_FORCEFEEDBACK
DI8DEVCLASS_ALL DI8DEVCLASS_DEVICE DI8DEVCLASS_POINTER DI8DEVCLASS_KEYBOARD DI8DEVCLASS_GAMECTRL DI8DEVTYPE_MOUSE DI8DEVTYPE_KEYBOARD DI8DEVTYPE_JOYSTICK DI8DEVTYPE_GAMEPAD DIDEVTYPE_HID
DISCL_EXCLUSIVE DISCL_NONEXCLUSIVE DISCL_FOREGROUND DISCL_BACKGROUND DIERR_NOTACQUIRED DIERR_INPUTLOST DIERR_ACQUIRED DIERR_NOTINITIALIZED DIERR_OBJECTNOTFOUND DIERR_NOTBUFFERED DIERR_OLDDIRECTINPUTVERSION
DIERR_DEVICENOTREG DIK_MUTE DIK_VOLUMEDOWN DIK_VOLUMEUP
STATUS_NOT_SUPPORTED STATUS_INVALID_PARAMETER D3DDDIFMT_R8G8B8 D3DDDIFMT_A8R8G8B8 D3DDDIFMT_X8R8G8B8 D3DDDIFMT_R5G6B5 D3DDDIFMT_X1R5G5B5 D3DDDIFMT_A1R5G5B5 D3DDDIFMT_P8
XINPUT_GAMEPAD_DPAD_UP XINPUT_GAMEPAD_DPAD_DOWN XINPUT_GAMEPAD_DPAD_LEFT XINPUT_GAMEPAD_DPAD_RIGHT XINPUT_GAMEPAD_START XINPUT_GAMEPAD_BACK XINPUT_GAMEPAD_LEFT_THUMB XINPUT_GAMEPAD_RIGHT_THUMB
XINPUT_GAMEPAD_LEFT_SHOULDER XINPUT_GAMEPAD_RIGHT_SHOULDER XINPUT_GAMEPAD_A XINPUT_GAMEPAD_B XINPUT_GAMEPAD_X XINPUT_GAMEPAD_Y XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE
XINPUT_GAMEPAD_RIGHT_THUMB_DEADZONE XINPUT_GAMEPAD_TRIGGER_THRESHOLD XINPUT_DEVTYPE_GAMEPAD XINPUT_DEVSUBTYPE_GAMEPAD XINPUT_CAPS_FFB_SUPPORTED XINPUT_CAPS_WIRELESS XINPUT_FLAG_GAMEPAD
XINPUT_KEYSTROKE_KEYDOWN XINPUT_KEYSTROKE_KEYUP XUSER_INDEX_ANY XUSER_MAX_COUNT BATTERY_DEVTYPE_GAMEPAD BATTERY_TYPE_DISCONNECTED BATTERY_TYPE_WIRED BATTERY_TYPE_UNKNOWN BATTERY_LEVEL_EMPTY
BATTERY_LEVEL_LOW BATTERY_LEVEL_MEDIUM BATTERY_LEVEL_FULL VK_PAD_A VK_PAD_B VK_PAD_X VK_PAD_Y VK_PAD_RSHOULDER VK_PAD_LSHOULDER VK_PAD_LTRIGGER VK_PAD_RTRIGGER VK_PAD_DPAD_UP VK_PAD_DPAD_DOWN
VK_PAD_DPAD_LEFT VK_PAD_DPAD_RIGHT VK_PAD_START VK_PAD_BACK VK_PAD_LTHUMB_PRESS VK_PAD_RTHUMB_PRESS VK_PAD_LTHUMB_UP VK_PAD_LTHUMB_DOWN VK_PAD_LTHUMB_RIGHT VK_PAD_LTHUMB_LEFT VK_PAD_LTHUMB_UPLEFT
VK_PAD_LTHUMB_UPRIGHT VK_PAD_LTHUMB_DOWNRIGHT VK_PAD_LTHUMB_DOWNLEFT VK_PAD_RTHUMB_UP ERROR_BAD_ARGUMENTS ERROR_DEVICE_NOT_CONNECTED ERROR_EMPTY
KSDATAFORMAT_SUBTYPE_PCM KSDATAFORMAT_SUBTYPE_IEEE_FLOAT WAVE_FORMAT_EXTENSIBLE VT_I2 VT_I4 VT_R4 VT_R8 VT_CY VT_DATE VT_BSTR VT_DISPATCH VT_ERROR VT_BOOL VT_VARIANT VT_UNKNOWN VT_DECIMAL VT_I1
VT_UI1 VT_UI2 VT_UI4 VT_I8 VT_UI8 VT_INT VT_UINT VT_LPSTR VT_LPWSTR VT_FILETIME VT_BLOB VT_STREAM VT_STORED_OBJECT VT_BLOB_OBJECT VT_CLSID VT_VECTOR VT_ARRAY VT_BYREF
DIK_ESCAPE DIK_1 DIK_0 DIK_MINUS DIK_EQUALS DIK_BACK DIK_TAB DIK_Q DIK_P DIK_LBRACKET DIK_RBRACKET DIK_RETURN DIK_LCONTROL DIK_A DIK_L DIK_SEMICOLON DIK_APOSTROPHE DIK_GRAVE DIK_LSHIFT DIK_BACKSLASH DIK_Z DIK_M DIK_COMMA DIK_PERIOD DIK_SLASH DIK_RSHIFT DIK_MULTIPLY DIK_LMENU DIK_SPACE DIK_CAPITAL DIK_F1 DIK_F10 DIK_NUMLOCK DIK_SCROLL DIK_NUMPAD7 DIK_SUBTRACT DIK_NUMPAD4 DIK_ADD DIK_NUMPAD1 DIK_NUMPAD0 DIK_DECIMAL DIK_OEM_102 DIK_F11 DIK_F12 DIK_NUMPADENTER DIK_RCONTROL DIK_DIVIDE DIK_SYSRQ DIK_RMENU DIK_PAUSE DIK_HOME DIK_UP DIK_PRIOR DIK_LEFT DIK_RIGHT DIK_END DIK_DOWN DIK_NEXT DIK_INSERT DIK_DELETE DIK_LWIN DIK_RWIN DIK_APPS'''.split()


def guid(n):
    h = '%032X' % n
    return 'guid("%s-%s-%s-%s-%s")' % (h[:8], h[8:12], h[12:16], h[16:20], h[20:])


def last(t):
    return t.strip().split('::')[-1]


def size(t, long):
    """(how long, how it's lined up) of a type, in a program whose addresses are `long` bytes."""
    t = t.strip()
    if t.startswith(('*', 'Option<', 'core::option', 'unsafe extern', 'core::mem::ManuallyDrop')):
        return long, long
    m = re.fullmatch(r'\[(.+); (\d+)\]', t)
    if m:
        s, a = size(m.group(1), long)
        return s * int(m.group(2)), a
    n = last(t)
    plain = {'u8': 1, 'i8': 1, 'u16': 2, 'i16': 2, 'u32': 4, 'i32': 4, 'f32': 4, 'BOOL': 4, 'HRESULT': 4, 'u64': 8, 'i64': 8, 'f64': 8, 'usize': long, 'isize': long, 'PCWSTR': long, 'PWSTR': long, 'PCSTR': long, 'PSTR': long}
    if n in plain:
        return plain[n], plain[n]
    if n == 'GUID':
        return 16, 4
    m = re.search(r'pub struct %s\(pub (.+?)\);' % re.escape(n), ALL)
    if m:
        return size(m.group(1), long)
    m = re.search(r'pub type %s = (.+?);' % re.escape(n), ALL)
    if m:
        return long, long      # (a function of the program's)
    s, a, _ = layout(n, long)
    return s, a


def layout(n, long):
    m = re.search(r'((?:#\[[^\n]*\]\n)*)pub (struct|union) %s \{\n(.*?)\n\}' % re.escape(n), ALL, re.S)
    if not m:
        raise SystemExit('no layout of ' + n)
    packed = re.search(r'packed\((\d+)\)', m.group(1))
    most, at, big, out = int(packed.group(1)) if packed else 99, 0, 1, []
    for f, t in re.findall(r'^\s*pub (\w+): (.+?),$', m.group(3), re.M):
        s, a = size(t, long)
        a = min(a, most)
        big = max(big, a)
        if m.group(2) == 'union':
            out.append((f, 0))
            at = max(at, s)
        else:
            at = -(-at // a) * a
            out.append((f, at))
            at += s
    return -(-at // big) * big, big, out


def travels(t):
    """How one thing travels: p an address, f a broken number, 4 or 8 bytes."""
    if last(t) == 'f32' and not t.strip().startswith('*'):
        return 'f'
    a, b = size(t, 8)[0], size(t, 4)[0]
    return 'p' if (a, b) == (8, 4) else '8' if a == 8 else '4' if a <= 4 else 'g'


def split(t):
    out, deep, now = [], 0, ''
    for c in t:
        deep += (c in '([<') - (c in ')]>')
        if c == ',' and not deep:
            out.append(now)
            now = ''
        else:
            now += c
    return [x for x in out + [now] if x.strip()]


def functions(n):
    body = re.search(r'pub struct %s_Vtbl \{\n(.*?)\n\}' % n, ALL, re.S).group(1)
    out = []
    for f, t in re.findall(r'^\s*pub (\w+): (.+?),$', body, re.M):
        if f == 'base__':
            b = last(t)[:-5]
            out += [] if b == 'IUnknown' else functions(b)
            continue
        if t == 'usize':
            raise SystemExit("%s.%s isn't said (a feature is off)" % (n, f))
        m = re.fullmatch(r'unsafe extern "system" fn\((.*)\)(?: -> (.+))?', t)
        out.append((f, ''.join(travels(x) for x in split(m.group(1))[1:]), travels(m.group(2)) if m.group(2) else ''))
    return out


print('''//! What Windows' interfaces look like to a program: numbers, ids, the order of functions, and where things are in each struct. Written by tools/windows.py
//! from Microsoft's own `windows` crate 0.101.0 (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Don't change it by hand.
#![allow(dead_code, non_upper_case_globals)]

use crate::com::{guid, Guid, Hr};
''')
bad = []
for c in CONSTANTS:
    m = re.search(r'pub const %s: (.+?) = (.+?);' % re.escape(c), ALL)
    if not m:
        bad.append(c)
        continue
    t, v = m.groups()
    ids = re.findall(r'from_u128\((\w+)\)', v)
    num = re.search(r'\((-?(?:0x)?[0-9A-Fa-f_]+?)(?:_[ui]\d+)?(?: as _)?\)$|^(-?(?:0x)?[0-9A-Fa-f_]+)$', v)
    if 'PROPERTYKEY' in t:
        print('pub const %s: (Guid, u32) = (%s, %s);' % (c, guid(int(ids[0], 16)), re.search(r'pid: (\d+)', v).group(1)))
    elif ids:
        print('pub const %s: Guid = %s;' % (c, guid(int(ids[0], 16))))
    elif num:
        n = int((num.group(1) or num.group(2)).replace('_', ''), 0)
        print('pub const %s: %s = %s;' % ((c, 'Hr', '0x%08xu32 as i32' % (n & 0xffffffff)) if 'HRESULT' in t or c.startswith('DIERR_') else (c, 'u32', str(n & 0xffffffff))))
    else:
        bad.append('%s = %s' % (c, v))
print('\n/// Each interface: its name, its id, and its functions after IUnknown\'s: what each takes (p an address, f a number with a point, 4 or 8 bytes) and gives.')
print("type Functions = &'static [(&'static str, &'static str, &'static str)];")
print("pub static INTERFACES: &[(&str, Guid, Functions)] = &[")
for i in INTERFACES:
    m = re.search(r'define_interface!\(%s, %s_Vtbl, 0x([0-9a-f_]+)\)' % (i, i), ALL)
    fs = functions(i)
    print('    ("%s", %s, &[%s]),' % (i, guid(int(m.group(1).replace('_', ''), 16)) if m else 'guid("0")', ', '.join('("%s", "%s", "%s")' % f for f in fs)))
print('];\n')
for i in INTERFACES:
    m = re.search(r'define_interface!\(%s, %s_Vtbl, 0x([0-9a-f_]+)\)' % (i, i), ALL)
    if m:
        print('pub const IID_%s: Guid = %s;' % (i, guid(int(m.group(1).replace('_', ''), 16))))
print('\n/// Where a function of the program\'s objects is in its list.')
print('pub mod at {')
for i in CALLED:
    first = 0 if 'Callback' in i and i.startswith('IXAudio2') else 3
    for k, f in enumerate(functions(i)):
        print('    pub const %s_%s: usize = %d;' % (i, f[0], k + first))
print('}\n')
print('/// Each struct: how long it is in a 64 and in a 32 bit program, and where each of its parts is.')
print("type Parts = &'static [(&'static str, usize, usize)];")
print('pub static STRUCTS: &[(&str, usize, usize, Parts)] = &[')
for s in STRUCTS:
    try:
        a, _, x = layout(s, 8)
        b, _, y = layout(s, 4)
    except SystemExit as e:
        bad.append(str(e))
        continue
    print('    ("%s", %d, %d, &[%s]),' % (s, a, b, ', '.join('("%s", %d, %d)' % (f, p, q) for (f, p), (_, q) in zip(x, y))))
print('];')
if bad:
    print('missing: ' + ', '.join(bad), file=sys.stderr)
