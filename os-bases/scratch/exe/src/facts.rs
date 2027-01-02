//! What Windows' interfaces look like to a program: numbers, ids, the order of functions, and where things are in each struct. Written by tools/windows.py
//! from Microsoft's own `windows` crate 0.101.0 (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Don't change it by hand.
#![allow(dead_code, non_upper_case_globals)]

use crate::com::{guid, Guid, Hr};

pub const S_OK: Hr = 0x00000000u32 as i32;
pub const S_FALSE: Hr = 0x00000001u32 as i32;
pub const E_NOTIMPL: Hr = 0x80004001u32 as i32;
pub const E_NOINTERFACE: Hr = 0x80004002u32 as i32;
pub const E_POINTER: Hr = 0x80004003u32 as i32;
pub const E_FAIL: Hr = 0x80004005u32 as i32;
pub const E_INVALIDARG: Hr = 0x80070057u32 as i32;
pub const E_OUTOFMEMORY: Hr = 0x8007000eu32 as i32;
pub const REGDB_E_CLASSNOTREG: Hr = 0x80040154u32 as i32;
pub const CLASS_E_NOAGGREGATION: Hr = 0x80040110u32 as i32;
pub const CO_E_CLASSSTRING: Hr = 0x800401f3u32 as i32;
pub const CO_E_NOTINITIALIZED: Hr = 0x800401f0u32 as i32;
pub const RPC_E_CHANGED_MODE: Hr = 0x80010106u32 as i32;
pub const RPC_S_CALLPENDING: Hr = 0x80010115u32 as i32;
pub const CO_S_NOTALLINTERFACES: Hr = 0x00080012u32 as i32;
pub const CO_E_ERRORINDLL: Hr = 0x800401f9u32 as i32;
pub const STG_E_ACCESSDENIED: Hr = 0x80030005u32 as i32;
pub const STG_E_INVALIDPARAMETER: Hr = 0x80030057u32 as i32;
pub const DISP_E_BADVARTYPE: Hr = 0x80020008u32 as i32;
pub const DISP_E_TYPEMISMATCH: Hr = 0x80020005u32 as i32;
pub const DISP_E_BADINDEX: Hr = 0x8002000bu32 as i32;
pub const DISP_E_OVERFLOW: Hr = 0x8002000au32 as i32;
pub const DISP_E_ARRAYISLOCKED: Hr = 0x8002000du32 as i32;
pub const AUDCLNT_E_NOT_INITIALIZED: Hr = 0x88890001u32 as i32;
pub const AUDCLNT_E_ALREADY_INITIALIZED: Hr = 0x88890002u32 as i32;
pub const AUDCLNT_E_WRONG_ENDPOINT_TYPE: Hr = 0x88890003u32 as i32;
pub const AUDCLNT_E_DEVICE_INVALIDATED: Hr = 0x88890004u32 as i32;
pub const AUDCLNT_E_NOT_STOPPED: Hr = 0x88890005u32 as i32;
pub const AUDCLNT_E_BUFFER_TOO_LARGE: Hr = 0x88890006u32 as i32;
pub const AUDCLNT_E_OUT_OF_ORDER: Hr = 0x88890007u32 as i32;
pub const AUDCLNT_E_UNSUPPORTED_FORMAT: Hr = 0x88890008u32 as i32;
pub const AUDCLNT_E_INVALID_SIZE: Hr = 0x88890009u32 as i32;
pub const AUDCLNT_E_BUFFER_OPERATION_PENDING: Hr = 0x8889000bu32 as i32;
pub const AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED: Hr = 0x8889000eu32 as i32;
pub const AUDCLNT_E_EVENTHANDLE_NOT_EXPECTED: Hr = 0x88890011u32 as i32;
pub const AUDCLNT_E_EVENTHANDLE_NOT_SET: Hr = 0x88890014u32 as i32;
pub const AUDCLNT_E_INVALID_DEVICE_PERIOD: Hr = 0x88890020u32 as i32;
pub const AUDCLNT_E_ENDPOINT_OFFLOAD_NOT_CAPABLE: Hr = 0x88890022u32 as i32;
pub const AUDCLNT_S_BUFFER_EMPTY: Hr = 0x08890001u32 as i32;
pub const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 131072;
pub const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 262144;
pub const AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY: u32 = 1;
pub const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 2;
pub const AUDIOCLOCK_CHARACTERISTIC_FIXED_FREQ: u32 = 1;
pub const DEVICE_STATE_ACTIVE: u32 = 1;
pub const DEVICE_STATE_NOTPRESENT: u32 = 4;
pub const MMDeviceEnumerator: Guid = guid("BCDE0395-E52F-467C-8E3D-C4579291692E");
pub const PKEY_AudioEndpoint_FormFactor: (Guid, u32) = (guid("1DA5D803-D492-4EDD-8C23-E0C0FFEE7F0E"), 0);
pub const PKEY_AudioEndpoint_GUID: (Guid, u32) = (guid("1DA5D803-D492-4EDD-8C23-E0C0FFEE7F0E"), 4);
pub const PKEY_AudioEngine_DeviceFormat: (Guid, u32) = (guid("F19F064D-082C-4E27-BC73-6882A1BB8E4C"), 0);
pub const PKEY_Device_FriendlyName: (Guid, u32) = (guid("A45C254E-DF1C-4EFD-8020-67D146A850E0"), 14);
pub const PKEY_Device_DeviceDesc: (Guid, u32) = (guid("A45C254E-DF1C-4EFD-8020-67D146A850E0"), 2);
pub const PKEY_DeviceInterface_FriendlyName: (Guid, u32) = (guid("026E516E-B814-414B-83CD-856D6FEF4822"), 2);
pub const Speakers: u32 = 1;
pub const Headphones: u32 = 3;
pub const Microphone: u32 = 4;
pub const Headset: u32 = 5;
pub const DigitalAudioDisplayDevice: u32 = 9;
pub const AudioSessionStateActive: u32 = 1;
pub const MMSYSERR_ERROR: u32 = 1;
pub const MMSYSERR_BADDEVICEID: u32 = 2;
pub const MMSYSERR_ALLOCATED: u32 = 4;
pub const MMSYSERR_INVALHANDLE: u32 = 5;
pub const MMSYSERR_NODRIVER: u32 = 6;
pub const MMSYSERR_NOMEM: u32 = 7;
pub const MMSYSERR_NOTSUPPORTED: u32 = 8;
pub const MMSYSERR_INVALFLAG: u32 = 10;
pub const MMSYSERR_INVALPARAM: u32 = 11;
pub const WAVERR_BADFORMAT: u32 = 32;
pub const WAVERR_STILLPLAYING: u32 = 33;
pub const WAVERR_UNPREPARED: u32 = 34;
pub const WHDR_DONE: u32 = 1;
pub const WHDR_PREPARED: u32 = 2;
pub const WHDR_BEGINLOOP: u32 = 4;
pub const WHDR_ENDLOOP: u32 = 8;
pub const WHDR_INQUEUE: u32 = 16;
pub const MM_WOM_OPEN: u32 = 955;
pub const MM_WOM_CLOSE: u32 = 956;
pub const MM_WOM_DONE: u32 = 957;
pub const MM_WIM_OPEN: u32 = 958;
pub const MM_WIM_CLOSE: u32 = 959;
pub const MM_WIM_DATA: u32 = 960;
pub const CALLBACK_WINDOW: u32 = 65536;
pub const CALLBACK_THREAD: u32 = 131072;
pub const CALLBACK_FUNCTION: u32 = 196608;
pub const CALLBACK_EVENT: u32 = 327680;
pub const WAVE_FORMAT_QUERY: u32 = 1;
pub const TIME_MS: u32 = 1;
pub const TIME_SAMPLES: u32 = 2;
pub const TIME_BYTES: u32 = 4;
pub const WAVECAPS_VOLUME: u32 = 4;
pub const WAVECAPS_LRVOLUME: u32 = 8;
pub const WAVECAPS_SAMPLEACCURATE: u32 = 32;
pub const SND_ASYNC: u32 = 1;
pub const SND_NODEFAULT: u32 = 2;
pub const SND_MEMORY: u32 = 4;
pub const SND_LOOP: u32 = 8;
pub const SND_NOSTOP: u32 = 16;
pub const SND_PURGE: u32 = 64;
pub const SND_ALIAS: u32 = 65536;
pub const SND_RESOURCE: u32 = 262148;
pub const SND_FILENAME: u32 = 131072;
pub const TIME_PERIODIC: u32 = 1;
pub const TIME_CALLBACK_EVENT_SET: u32 = 16;
pub const TIME_CALLBACK_EVENT_PULSE: u32 = 32;
pub const TIMERR_NOCANDO: u32 = 97;
pub const MMIO_FINDCHUNK: u32 = 16;
pub const MMIO_FINDRIFF: u32 = 32;
pub const MMIO_FINDLIST: u32 = 64;
pub const MMIO_TOUPPER: u32 = 16;
pub const MMIO_WRITE: u32 = 1;
pub const MMIO_READWRITE: u32 = 2;
pub const MMIO_CREATE: u32 = 4096;
pub const MMIOERR_FILENOTFOUND: u32 = 257;
pub const MMIOERR_CHUNKNOTFOUND: u32 = 265;
pub const MMIOERR_CANNOTWRITE: u32 = 262;
pub const JOYERR_NOERROR: u32 = 0;
pub const JOYERR_PARMS: u32 = 165;
pub const JOYERR_NOCANDO: u32 = 166;
pub const JOYERR_UNPLUGGED: u32 = 167;
pub const JOY_RETURNX: u32 = 1;
pub const JOY_RETURNY: u32 = 2;
pub const JOY_RETURNZ: u32 = 4;
pub const JOY_RETURNR: u32 = 8;
pub const JOY_RETURNU: u32 = 16;
pub const JOY_RETURNV: u32 = 32;
pub const JOY_RETURNPOV: u32 = 64;
pub const JOY_RETURNPOVCTS: u32 = 512;
pub const JOY_RETURNBUTTONS: u32 = 128;
pub const JOY_RETURNRAWDATA: u32 = 256;
pub const JOYCAPS_HASZ: u32 = 1;
pub const JOYCAPS_HASR: u32 = 2;
pub const JOYCAPS_HASU: u32 = 4;
pub const JOYCAPS_HASV: u32 = 8;
pub const JOYCAPS_HASPOV: u32 = 16;
pub const JOYCAPS_POV4DIR: u32 = 32;
pub const JOYCAPS_POVCTS: u32 = 64;
pub const CLSID_DirectSound: Guid = guid("47D4D946-62E8-11CF-93BC-444553540000");
pub const CLSID_DirectSound8: Guid = guid("3901CC3F-84B5-4FA4-BA35-AA8172B8A09B");
pub const CLSID_DirectSoundCapture: Guid = guid("B0210780-89CD-11D0-AF08-00A0C925CD16");
pub const CLSID_DirectSoundCapture8: Guid = guid("E4BCAC13-7F99-4908-9A8E-74E3BF24B6E1");
pub const DSDEVID_DefaultPlayback: Guid = guid("DEF00000-9C6D-47ED-AAF1-4DDA8F2B5C03");
pub const DSDEVID_DefaultCapture: Guid = guid("DEF00001-9C6D-47ED-AAF1-4DDA8F2B5C03");
pub const DSBCAPS_PRIMARYBUFFER: u32 = 1;
pub const DSBCAPS_STATIC: u32 = 2;
pub const DSBCAPS_LOCHARDWARE: u32 = 4;
pub const DSBCAPS_LOCSOFTWARE: u32 = 8;
pub const DSBCAPS_CTRL3D: u32 = 16;
pub const DSBCAPS_CTRLFREQUENCY: u32 = 32;
pub const DSBCAPS_CTRLPAN: u32 = 64;
pub const DSBCAPS_CTRLVOLUME: u32 = 128;
pub const DSBCAPS_CTRLPOSITIONNOTIFY: u32 = 256;
pub const DSBCAPS_CTRLFX: u32 = 512;
pub const DSBCAPS_MUTE3DATMAXDISTANCE: u32 = 131072;
pub const DSBSTATUS_PLAYING: u32 = 1;
pub const DSBSTATUS_LOOPING: u32 = 4;
pub const DSBPLAY_LOOPING: u32 = 1;
pub const DSBLOCK_FROMWRITECURSOR: u32 = 1;
pub const DSBLOCK_ENTIREBUFFER: u32 = 2;
pub const DSBPN_OFFSETSTOP: u32 = 4294967295;
pub const DS3DMODE_NORMAL: u32 = 0;
pub const DS3DMODE_HEADRELATIVE: u32 = 1;
pub const DS3DMODE_DISABLE: u32 = 2;
pub const DSCBLOCK_ENTIREBUFFER: u32 = 1;
pub const DSCBSTART_LOOPING: u32 = 1;
pub const DSCBSTATUS_CAPTURING: u32 = 1;
pub const DSCBSTATUS_LOOPING: u32 = 2;
pub const DSBFREQUENCY_MIN: u32 = 100;
pub const DSBFREQUENCY_MAX: u32 = 200000;
pub const DSBPAN_LEFT: u32 = 4294957296;
pub const DSBPAN_RIGHT: u32 = 10000;
pub const DSBVOLUME_MIN: u32 = 4294957296;
pub const DSBVOLUME_MAX: u32 = 0;
pub const XAUDIO2_E_INVALID_CALL: Hr = 0x88960001u32 as i32;
pub const XAUDIO2_E_XAPO_CREATION_FAILED: Hr = 0x88960003u32 as i32;
pub const CLSID_DirectInput8: Guid = guid("25E609E4-B259-11CF-BFC7-444553540000");
pub const GUID_SysMouse: Guid = guid("6F1D2B60-D5A0-11CF-BFC7-444553540000");
pub const GUID_SysKeyboard: Guid = guid("6F1D2B61-D5A0-11CF-BFC7-444553540000");
pub const GUID_XAxis: Guid = guid("A36D02E0-C9F3-11CF-BFC7-444553540000");
pub const GUID_YAxis: Guid = guid("A36D02E1-C9F3-11CF-BFC7-444553540000");
pub const GUID_ZAxis: Guid = guid("A36D02E2-C9F3-11CF-BFC7-444553540000");
pub const GUID_RxAxis: Guid = guid("A36D02F4-C9F3-11CF-BFC7-444553540000");
pub const GUID_RyAxis: Guid = guid("A36D02F5-C9F3-11CF-BFC7-444553540000");
pub const GUID_RzAxis: Guid = guid("A36D02E3-C9F3-11CF-BFC7-444553540000");
pub const GUID_Slider: Guid = guid("A36D02E4-C9F3-11CF-BFC7-444553540000");
pub const GUID_Button: Guid = guid("A36D02F0-C9F3-11CF-BFC7-444553540000");
pub const GUID_Key: Guid = guid("55728220-D33C-11CF-BFC7-444553540000");
pub const GUID_POV: Guid = guid("A36D02F2-C9F3-11CF-BFC7-444553540000");
pub const DIDFT_RELAXIS: u32 = 1;
pub const DIDFT_ABSAXIS: u32 = 2;
pub const DIDFT_PSHBUTTON: u32 = 4;
pub const DIDFT_POV: u32 = 16;
pub const DIDFT_ANYINSTANCE: u32 = 16776960;
pub const DIDF_RELAXIS: u32 = 2;
pub const DIDOI_ASPECTPOSITION: u32 = 256;
pub const DIPH_DEVICE: u32 = 0;
pub const DIPH_BYOFFSET: u32 = 1;
pub const DIPH_BYID: u32 = 2;
pub const DIGDD_PEEK: u32 = 1;
pub const DIDC_ATTACHED: u32 = 1;
pub const DIEDFL_FORCEFEEDBACK: u32 = 256;
pub const DI8DEVCLASS_ALL: u32 = 0;
pub const DI8DEVCLASS_DEVICE: u32 = 1;
pub const DI8DEVCLASS_POINTER: u32 = 2;
pub const DI8DEVCLASS_KEYBOARD: u32 = 3;
pub const DI8DEVCLASS_GAMECTRL: u32 = 4;
pub const DI8DEVTYPE_MOUSE: u32 = 18;
pub const DI8DEVTYPE_KEYBOARD: u32 = 19;
pub const DI8DEVTYPE_JOYSTICK: u32 = 20;
pub const DI8DEVTYPE_GAMEPAD: u32 = 21;
pub const DIDEVTYPE_HID: u32 = 65536;
pub const DISCL_EXCLUSIVE: u32 = 1;
pub const DISCL_NONEXCLUSIVE: u32 = 2;
pub const DISCL_FOREGROUND: u32 = 4;
pub const DISCL_BACKGROUND: u32 = 8;
pub const DIERR_NOTACQUIRED: Hr = 0x8007000cu32 as i32;
pub const DIERR_INPUTLOST: Hr = 0x8007001eu32 as i32;
pub const DIERR_ACQUIRED: Hr = 0x800700aau32 as i32;
pub const DIERR_NOTINITIALIZED: Hr = 0x80070015u32 as i32;
pub const DIERR_OBJECTNOTFOUND: Hr = 0x80070002u32 as i32;
pub const DIERR_NOTBUFFERED: Hr = 0x80040207u32 as i32;
pub const DIERR_OLDDIRECTINPUTVERSION: Hr = 0x8007047eu32 as i32;
pub const DIERR_DEVICENOTREG: Hr = 0x80040154u32 as i32;
pub const DIK_MUTE: u32 = 160;
pub const DIK_VOLUMEDOWN: u32 = 174;
pub const DIK_VOLUMEUP: u32 = 176;
pub const STATUS_NOT_SUPPORTED: u32 = 3221225659;
pub const STATUS_INVALID_PARAMETER: u32 = 3221225485;
pub const D3DDDIFMT_R8G8B8: u32 = 20;
pub const D3DDDIFMT_A8R8G8B8: u32 = 21;
pub const D3DDDIFMT_X8R8G8B8: u32 = 22;
pub const D3DDDIFMT_R5G6B5: u32 = 23;
pub const D3DDDIFMT_X1R5G5B5: u32 = 24;
pub const D3DDDIFMT_A1R5G5B5: u32 = 25;
pub const D3DDDIFMT_P8: u32 = 41;
pub const WM_INPUT: u32 = 255;
pub const RIM_INPUT: u32 = 0;
pub const RIM_TYPEMOUSE: u32 = 0;
pub const RIM_TYPEKEYBOARD: u32 = 1;
pub const RID_INPUT: u32 = 268435459;
pub const RID_HEADER: u32 = 268435461;
pub const RIDI_DEVICENAME: u32 = 536870919;
pub const RIDI_DEVICEINFO: u32 = 536870923;
pub const RIDI_PREPARSEDDATA: u32 = 536870917;
pub const RIDEV_REMOVE: u32 = 1;
pub const RIDEV_INPUTSINK: u32 = 256;
pub const RIDEV_NOLEGACY: u32 = 48;
pub const RIDEV_EXMODEMASK: u32 = 240;
pub const RI_MOUSE_LEFT_BUTTON_DOWN: u32 = 1;
pub const RI_MOUSE_LEFT_BUTTON_UP: u32 = 2;
pub const RI_MOUSE_RIGHT_BUTTON_DOWN: u32 = 4;
pub const RI_MOUSE_RIGHT_BUTTON_UP: u32 = 8;
pub const RI_MOUSE_MIDDLE_BUTTON_DOWN: u32 = 16;
pub const RI_MOUSE_MIDDLE_BUTTON_UP: u32 = 32;
pub const RI_MOUSE_BUTTON_4_DOWN: u32 = 64;
pub const RI_MOUSE_BUTTON_4_UP: u32 = 128;
pub const RI_MOUSE_BUTTON_5_DOWN: u32 = 256;
pub const RI_MOUSE_BUTTON_5_UP: u32 = 512;
pub const RI_MOUSE_WHEEL: u32 = 1024;
pub const RI_MOUSE_HWHEEL: u32 = 2048;
pub const RI_KEY_MAKE: u32 = 0;
pub const RI_KEY_BREAK: u32 = 1;
pub const RI_KEY_E0: u32 = 2;
pub const XINPUT_GAMEPAD_DPAD_UP: u32 = 1;
pub const XINPUT_GAMEPAD_DPAD_DOWN: u32 = 2;
pub const XINPUT_GAMEPAD_DPAD_LEFT: u32 = 4;
pub const XINPUT_GAMEPAD_DPAD_RIGHT: u32 = 8;
pub const XINPUT_GAMEPAD_START: u32 = 16;
pub const XINPUT_GAMEPAD_BACK: u32 = 32;
pub const XINPUT_GAMEPAD_LEFT_THUMB: u32 = 64;
pub const XINPUT_GAMEPAD_RIGHT_THUMB: u32 = 128;
pub const XINPUT_GAMEPAD_LEFT_SHOULDER: u32 = 256;
pub const XINPUT_GAMEPAD_RIGHT_SHOULDER: u32 = 512;
pub const XINPUT_GAMEPAD_A: u32 = 4096;
pub const XINPUT_GAMEPAD_B: u32 = 8192;
pub const XINPUT_GAMEPAD_X: u32 = 16384;
pub const XINPUT_GAMEPAD_Y: u32 = 32768;
pub const XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE: u32 = 7849;
pub const XINPUT_GAMEPAD_RIGHT_THUMB_DEADZONE: u32 = 8689;
pub const XINPUT_GAMEPAD_TRIGGER_THRESHOLD: u32 = 30;
pub const XINPUT_DEVTYPE_GAMEPAD: u32 = 1;
pub const XINPUT_DEVSUBTYPE_GAMEPAD: u32 = 1;
pub const XINPUT_CAPS_FFB_SUPPORTED: u32 = 1;
pub const XINPUT_CAPS_WIRELESS: u32 = 2;
pub const XINPUT_FLAG_GAMEPAD: u32 = 1;
pub const ShellLink: Guid = guid("00021401-0000-0000-C000-000000000046");
pub const XINPUT_KEYSTROKE_KEYDOWN: u32 = 1;
pub const XINPUT_KEYSTROKE_KEYUP: u32 = 2;
pub const XUSER_INDEX_ANY: u32 = 255;
pub const XUSER_MAX_COUNT: u32 = 4;
pub const BATTERY_DEVTYPE_GAMEPAD: u32 = 0;
pub const BATTERY_TYPE_DISCONNECTED: u32 = 0;
pub const BATTERY_TYPE_WIRED: u32 = 1;
pub const BATTERY_TYPE_UNKNOWN: u32 = 255;
pub const BATTERY_LEVEL_EMPTY: u32 = 0;
pub const BATTERY_LEVEL_LOW: u32 = 1;
pub const BATTERY_LEVEL_MEDIUM: u32 = 2;
pub const BATTERY_LEVEL_FULL: u32 = 3;
pub const VK_PAD_A: u32 = 22528;
pub const VK_PAD_B: u32 = 22529;
pub const VK_PAD_X: u32 = 22530;
pub const VK_PAD_Y: u32 = 22531;
pub const VK_PAD_RSHOULDER: u32 = 22532;
pub const VK_PAD_LSHOULDER: u32 = 22533;
pub const VK_PAD_LTRIGGER: u32 = 22534;
pub const VK_PAD_RTRIGGER: u32 = 22535;
pub const VK_PAD_DPAD_UP: u32 = 22544;
pub const VK_PAD_DPAD_DOWN: u32 = 22545;
pub const VK_PAD_DPAD_LEFT: u32 = 22546;
pub const VK_PAD_DPAD_RIGHT: u32 = 22547;
pub const VK_PAD_START: u32 = 22548;
pub const VK_PAD_BACK: u32 = 22549;
pub const VK_PAD_LTHUMB_PRESS: u32 = 22550;
pub const VK_PAD_RTHUMB_PRESS: u32 = 22551;
pub const VK_PAD_LTHUMB_UP: u32 = 22560;
pub const VK_PAD_LTHUMB_DOWN: u32 = 22561;
pub const VK_PAD_LTHUMB_RIGHT: u32 = 22562;
pub const VK_PAD_LTHUMB_LEFT: u32 = 22563;
pub const VK_PAD_LTHUMB_UPLEFT: u32 = 22564;
pub const VK_PAD_LTHUMB_UPRIGHT: u32 = 22565;
pub const VK_PAD_LTHUMB_DOWNRIGHT: u32 = 22566;
pub const VK_PAD_LTHUMB_DOWNLEFT: u32 = 22567;
pub const VK_PAD_RTHUMB_UP: u32 = 22576;
pub const ERROR_BAD_ARGUMENTS: u32 = 160;
pub const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
pub const ERROR_EMPTY: u32 = 4306;
pub const KSDATAFORMAT_SUBTYPE_PCM: Guid = guid("00000001-0000-0010-8000-00AA00389B71");
pub const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = guid("00000003-0000-0010-8000-00AA00389B71");
pub const WAVE_FORMAT_EXTENSIBLE: u32 = 65534;
pub const VT_I2: u32 = 2;
pub const VT_I4: u32 = 3;
pub const VT_R4: u32 = 4;
pub const VT_R8: u32 = 5;
pub const VT_CY: u32 = 6;
pub const VT_DATE: u32 = 7;
pub const VT_BSTR: u32 = 8;
pub const VT_DISPATCH: u32 = 9;
pub const VT_ERROR: u32 = 10;
pub const VT_BOOL: u32 = 11;
pub const VT_VARIANT: u32 = 12;
pub const VT_UNKNOWN: u32 = 13;
pub const VT_DECIMAL: u32 = 14;
pub const VT_I1: u32 = 16;
pub const VT_UI1: u32 = 17;
pub const VT_UI2: u32 = 18;
pub const VT_UI4: u32 = 19;
pub const VT_I8: u32 = 20;
pub const VT_UI8: u32 = 21;
pub const VT_INT: u32 = 22;
pub const VT_UINT: u32 = 23;
pub const VT_LPSTR: u32 = 30;
pub const VT_LPWSTR: u32 = 31;
pub const VT_FILETIME: u32 = 64;
pub const VT_BLOB: u32 = 65;
pub const VT_STREAM: u32 = 66;
pub const VT_STORED_OBJECT: u32 = 69;
pub const VT_BLOB_OBJECT: u32 = 70;
pub const VT_CLSID: u32 = 72;
pub const VT_VECTOR: u32 = 4096;
pub const VT_ARRAY: u32 = 8192;
pub const VT_BYREF: u32 = 16384;
pub const DIK_ESCAPE: u32 = 1;
pub const DIK_1: u32 = 2;
pub const DIK_0: u32 = 11;
pub const DIK_MINUS: u32 = 12;
pub const DIK_EQUALS: u32 = 13;
pub const DIK_BACK: u32 = 14;
pub const DIK_TAB: u32 = 15;
pub const DIK_Q: u32 = 16;
pub const DIK_P: u32 = 25;
pub const DIK_LBRACKET: u32 = 26;
pub const DIK_RBRACKET: u32 = 27;
pub const DIK_RETURN: u32 = 28;
pub const DIK_LCONTROL: u32 = 29;
pub const DIK_A: u32 = 30;
pub const DIK_L: u32 = 38;
pub const DIK_SEMICOLON: u32 = 39;
pub const DIK_APOSTROPHE: u32 = 40;
pub const DIK_GRAVE: u32 = 41;
pub const DIK_LSHIFT: u32 = 42;
pub const DIK_BACKSLASH: u32 = 43;
pub const DIK_Z: u32 = 44;
pub const DIK_M: u32 = 50;
pub const DIK_COMMA: u32 = 51;
pub const DIK_PERIOD: u32 = 52;
pub const DIK_SLASH: u32 = 53;
pub const DIK_RSHIFT: u32 = 54;
pub const DIK_MULTIPLY: u32 = 55;
pub const DIK_LMENU: u32 = 56;
pub const DIK_SPACE: u32 = 57;
pub const DIK_CAPITAL: u32 = 58;
pub const DIK_F1: u32 = 59;
pub const DIK_F10: u32 = 68;
pub const DIK_NUMLOCK: u32 = 69;
pub const DIK_SCROLL: u32 = 70;
pub const DIK_NUMPAD7: u32 = 71;
pub const DIK_SUBTRACT: u32 = 74;
pub const DIK_NUMPAD4: u32 = 75;
pub const DIK_ADD: u32 = 78;
pub const DIK_NUMPAD1: u32 = 79;
pub const DIK_NUMPAD0: u32 = 82;
pub const DIK_DECIMAL: u32 = 83;
pub const DIK_OEM_102: u32 = 86;
pub const DIK_F11: u32 = 87;
pub const DIK_F12: u32 = 88;
pub const DIK_NUMPADENTER: u32 = 156;
pub const DIK_RCONTROL: u32 = 157;
pub const DIK_DIVIDE: u32 = 181;
pub const DIK_SYSRQ: u32 = 183;
pub const DIK_RMENU: u32 = 184;
pub const DIK_PAUSE: u32 = 197;
pub const DIK_HOME: u32 = 199;
pub const DIK_UP: u32 = 200;
pub const DIK_PRIOR: u32 = 201;
pub const DIK_LEFT: u32 = 203;
pub const DIK_RIGHT: u32 = 205;
pub const DIK_END: u32 = 207;
pub const DIK_DOWN: u32 = 208;
pub const DIK_NEXT: u32 = 209;
pub const DIK_INSERT: u32 = 210;
pub const DIK_DELETE: u32 = 211;
pub const DIK_LWIN: u32 = 219;
pub const DIK_RWIN: u32 = 220;
pub const DIK_APPS: u32 = 221;
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_PATH_NOT_FOUND: u32 = 3;
pub const ERROR_NOT_SUPPORTED: u32 = 50;
pub const ERROR_BROKEN_PIPE: u32 = 109;
pub const ERROR_NO_DATA: u32 = 232;
pub const ERROR_PIPE_CONNECTED: u32 = 535;
pub const ERROR_PIPE_LISTENING: u32 = 536;
pub const ERROR_IO_PENDING: u32 = 997;
pub const ERROR_IO_INCOMPLETE: u32 = 996;
pub const ERROR_OPERATION_ABORTED: u32 = 995;
pub const ERROR_NOT_FOUND: u32 = 1168;
pub const ERROR_MORE_DATA: u32 = 234;
pub const ERROR_HANDLE_EOF: u32 = 38;
pub const ERROR_NO_MORE_ITEMS: u32 = 259;
pub const ERROR_KEY_DELETED: u32 = 1018;
pub const ERROR_REGISTRY_IO_FAILED: u32 = 1016;
pub const ERROR_BADDB: u32 = 1009;
pub const ERROR_UNSUPPORTED_TYPE: u32 = 1630;
pub const ERROR_PRIVILEGE_NOT_HELD: u32 = 1314;
pub const ERROR_NO_SUCH_PRIVILEGE: u32 = 1313;
pub const ERROR_NOT_ALL_ASSIGNED: u32 = 1300;
pub const ERROR_INVALID_SID: u32 = 1337;
pub const ERROR_NONE_MAPPED: u32 = 1332;
pub const ERROR_NO_TOKEN: u32 = 1008;
pub const ERROR_PARTIAL_COPY: u32 = 299;
pub const ERROR_NOT_A_REPARSE_POINT: u32 = 4390;
pub const ERROR_INVALID_NAME: u32 = 123;
pub const ERROR_INVALID_FUNCTION: u32 = 1;
pub const ERROR_BAD_LENGTH: u32 = 24;
pub const WAIT_TIMEOUT: u32 = 258;
pub const ERROR_NOACCESS: u32 = 998;
pub const ERROR_MR_MID_NOT_FOUND: u32 = 317;
pub const WSAEINTR: u32 = 10004;
pub const WSAEBADF: u32 = 10009;
pub const WSAEACCES: u32 = 10013;
pub const WSAEFAULT: u32 = 10014;
pub const WSAEINVAL: u32 = 10022;
pub const WSAEMFILE: u32 = 10024;
pub const WSAEWOULDBLOCK: u32 = 10035;
pub const WSAEALREADY: u32 = 10037;
pub const WSAENOTSOCK: u32 = 10038;
pub const WSAEDESTADDRREQ: u32 = 10039;
pub const WSAEMSGSIZE: u32 = 10040;
pub const WSAEPROTOTYPE: u32 = 10041;
pub const WSAENOPROTOOPT: u32 = 10042;
pub const WSAEPROTONOSUPPORT: u32 = 10043;
pub const WSAESOCKTNOSUPPORT: u32 = 10044;
pub const WSAEOPNOTSUPP: u32 = 10045;
pub const WSAEAFNOSUPPORT: u32 = 10047;
pub const WSAEADDRINUSE: u32 = 10048;
pub const WSAEADDRNOTAVAIL: u32 = 10049;
pub const WSAENETDOWN: u32 = 10050;
pub const WSAENETUNREACH: u32 = 10051;
pub const WSAENETRESET: u32 = 10052;
pub const WSAECONNABORTED: u32 = 10053;
pub const WSAECONNRESET: u32 = 10054;
pub const WSAENOBUFS: u32 = 10055;
pub const WSAEISCONN: u32 = 10056;
pub const WSAENOTCONN: u32 = 10057;
pub const WSAESHUTDOWN: u32 = 10058;
pub const WSAETIMEDOUT: u32 = 10060;
pub const WSAECONNREFUSED: u32 = 10061;
pub const WSAEHOSTDOWN: u32 = 10064;
pub const WSAEHOSTUNREACH: u32 = 10065;
pub const WSAHOST_NOT_FOUND: u32 = 11001;
pub const WSATRY_AGAIN: u32 = 11002;
pub const WSANO_RECOVERY: u32 = 11003;
pub const WSATYPE_NOT_FOUND: u32 = 10109;
pub const SO_REUSEADDR: u32 = 4;
pub const SO_KEEPALIVE: u32 = 8;
pub const SO_BROADCAST: u32 = 32;
pub const SO_LINGER: u32 = 128;
pub const SO_OOBINLINE: u32 = 256;
pub const SO_SNDBUF: u32 = 4097;
pub const SO_RCVBUF: u32 = 4098;
pub const SO_SNDTIMEO: u32 = 4101;
pub const SO_RCVTIMEO: u32 = 4102;
pub const SO_ERROR: u32 = 4103;
pub const SO_TYPE: u32 = 4104;
pub const SO_ACCEPTCONN: u32 = 2;
pub const SO_EXCLUSIVEADDRUSE: u32 = 4294967291;
pub const SOL_SOCKET: u32 = 65535;
pub const TCP_NODELAY: u32 = 1;
pub const TCP_KEEPIDLE: u32 = 3;
pub const TCP_KEEPCNT: u32 = 16;
pub const TCP_KEEPINTVL: u32 = 17;
pub const IP_TOS: u32 = 3;
pub const IP_TTL: u32 = 4;
pub const IP_MULTICAST_IF: u32 = 9;
pub const IP_MULTICAST_TTL: u32 = 10;
pub const IP_MULTICAST_LOOP: u32 = 11;
pub const IP_ADD_MEMBERSHIP: u32 = 12;
pub const IP_DROP_MEMBERSHIP: u32 = 13;
pub const IPV6_UNICAST_HOPS: u32 = 4;
pub const IPV6_V6ONLY: u32 = 27;
pub const IPV6_MULTICAST_HOPS: u32 = 10;
pub const IPV6_MULTICAST_LOOP: u32 = 11;
pub const IPV6_ADD_MEMBERSHIP: u32 = 12;
pub const IPV6_DROP_MEMBERSHIP: u32 = 13;
pub const AF_INET6: u32 = 23;
pub const FIONBIO: u32 = 2147772030;
pub const FIONREAD: u32 = 1074030207;
pub const FD_READ: u32 = 1;
pub const FD_WRITE: u32 = 2;
pub const FD_ACCEPT: u32 = 8;
pub const FD_CONNECT: u32 = 16;
pub const FD_CLOSE: u32 = 32;
pub const POLLRDNORM: u32 = 256;
pub const POLLRDBAND: u32 = 512;
pub const POLLWRNORM: u32 = 16;
pub const POLLERR: u32 = 1;
pub const POLLHUP: u32 = 2;
pub const POLLNVAL: u32 = 4;
pub const AI_NUMERICHOST: u32 = 4;
pub const AI_NUMERICSERV: u32 = 8;
pub const AI_ADDRCONFIG: u32 = 1024;
pub const AI_V4MAPPED: u32 = 2048;
pub const AI_CANONNAME: u32 = 2;
pub const NI_NOFQDN: u32 = 1;
pub const NI_NUMERICHOST: u32 = 2;
pub const NI_NAMEREQD: u32 = 4;
pub const NI_NUMERICSERV: u32 = 8;
pub const NI_DGRAM: u32 = 16;
pub const MSG_OOB: u32 = 1;
pub const MSG_PEEK: u32 = 2;
pub const MSG_DONTROUTE: u32 = 4;
pub const MSG_WAITALL: u32 = 8;
pub const WSA_FLAG_OVERLAPPED: u32 = 1;
pub const WSA_FLAG_NO_HANDLE_INHERIT: u32 = 128;
pub const RRF_RT_REG_NONE: u32 = 1;
pub const RRF_RT_REG_SZ: u32 = 2;
pub const RRF_RT_REG_EXPAND_SZ: u32 = 4;
pub const RRF_RT_REG_BINARY: u32 = 8;
pub const RRF_RT_REG_DWORD: u32 = 16;
pub const RRF_RT_REG_MULTI_SZ: u32 = 32;
pub const RRF_RT_REG_QWORD: u32 = 64;
pub const RRF_NOEXPAND: u32 = 268435456;
pub const RRF_ZEROONFAILURE: u32 = 536870912;
pub const REG_SZ: u32 = 1;
pub const REG_EXPAND_SZ: u32 = 2;
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;
pub const REG_MULTI_SZ: u32 = 7;
pub const REG_QWORD: u32 = 11;
pub const REG_CREATED_NEW_KEY: u32 = 1;
pub const REG_OPENED_EXISTING_KEY: u32 = 2;
pub const HKEY_CLASSES_ROOT: u32 = 2147483648;
pub const HKEY_CURRENT_USER: u32 = 2147483649;
pub const HKEY_LOCAL_MACHINE: u32 = 2147483650;
pub const HKEY_USERS: u32 = 2147483651;
pub const HKEY_CURRENT_CONFIG: u32 = 2147483653;
pub const FileBasicInfo: u32 = 0;
pub const FileStandardInfo: u32 = 1;
pub const FileNameInfo: u32 = 2;
pub const FileRenameInfo: u32 = 3;
pub const FileDispositionInfo: u32 = 4;
pub const FileAllocationInfo: u32 = 5;
pub const FileEndOfFileInfo: u32 = 6;
pub const FileAttributeTagInfo: u32 = 9;
pub const FileIdInfo: u32 = 18;
pub const FileDispositionInfoEx: u32 = 21;
pub const FileRenameInfoEx: u32 = 22;
pub const FILE_DISPOSITION_FLAG_DELETE: u32 = 1;
pub const FILE_DISPOSITION_FLAG_POSIX_SEMANTICS: u32 = 2;
pub const FILE_FLAG_OVERLAPPED: u32 = 1073741824;
pub const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 2097152;
pub const FILE_FLAG_DELETE_ON_CLOSE: u32 = 67108864;
pub const FILE_FLAG_BACKUP_SEMANTICS: u32 = 33554432;
pub const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 524288;
pub const IO_REPARSE_TAG_SYMLINK: u32 = 2684354572;
pub const FSCTL_GET_REPARSE_POINT: u32 = 589992;
pub const FSCTL_SET_SPARSE: u32 = 590020;
pub const FILE_NOTIFY_CHANGE_FILE_NAME: u32 = 1;
pub const FILE_NOTIFY_CHANGE_DIR_NAME: u32 = 2;
pub const FILE_NOTIFY_CHANGE_ATTRIBUTES: u32 = 4;
pub const FILE_NOTIFY_CHANGE_SIZE: u32 = 8;
pub const FILE_NOTIFY_CHANGE_LAST_WRITE: u32 = 16;
pub const FILE_NOTIFY_CHANGE_LAST_ACCESS: u32 = 32;
pub const FILE_NOTIFY_CHANGE_SECURITY: u32 = 256;
pub const FILE_ACTION_ADDED: u32 = 1;
pub const FILE_ACTION_REMOVED: u32 = 2;
pub const FILE_ACTION_MODIFIED: u32 = 3;
pub const FILE_ACTION_RENAMED_OLD_NAME: u32 = 4;
pub const FILE_ACTION_RENAMED_NEW_NAME: u32 = 5;
pub const FILE_CASE_PRESERVED_NAMES: u32 = 2;
pub const FILE_UNICODE_ON_DISK: u32 = 4;
pub const FILE_SUPPORTS_REPARSE_POINTS: u32 = 128;
pub const FILE_SUPPORTS_HARD_LINKS: u32 = 4194304;
pub const PIPE_TYPE_MESSAGE: u32 = 4;
pub const PIPE_READMODE_MESSAGE: u32 = 2;
pub const PIPE_NOWAIT: u32 = 1;
pub const TokenUser: u32 = 1;
pub const TokenGroups: u32 = 2;
pub const TokenPrivileges: u32 = 3;
pub const TokenOwner: u32 = 4;
pub const TokenPrimaryGroup: u32 = 5;
pub const TokenType: u32 = 8;
pub const TokenSessionId: u32 = 12;
pub const TokenElevationType: u32 = 18;
pub const TokenElevation: u32 = 20;
pub const TokenIntegrityLevel: u32 = 25;
pub const TokenVirtualizationAllowed: u32 = 23;
pub const TokenVirtualizationEnabled: u32 = 24;
pub const TokenUIAccess: u32 = 26;
pub const TokenIsAppContainer: u32 = 29;
pub const TokenHasRestrictions: u32 = 21;
pub const SE_DACL_PRESENT: u32 = 4;
pub const SE_SELF_RELATIVE: u32 = 32768;
pub const SE_FILE_OBJECT: u32 = 1;
pub const WinWorldSid: u32 = 1;
pub const WinInteractiveSid: u32 = 11;
pub const WinAuthenticatedUserSid: u32 = 17;
pub const WinLocalSystemSid: u32 = 22;
pub const WinBuiltinAdministratorsSid: u32 = 26;
pub const WinBuiltinUsersSid: u32 = 27;
pub const WinLocalSid: u32 = 2;
pub const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: u32 = 131074;
pub const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: u32 = 131094;
pub const PROC_THREAD_ATTRIBUTE_PARENT_PROCESS: u32 = 131072;
pub const JobObjectBasicAccountingInformation: u32 = 1;
pub const JobObjectBasicLimitInformation: u32 = 2;
pub const JobObjectExtendedLimitInformation: u32 = 9;
pub const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 8192;
pub const JOB_OBJECT_LIMIT_BREAKAWAY_OK: u32 = 2048;
pub const JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK: u32 = 4096;
pub const JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION: u32 = 1024;
pub const TH32CS_SNAPPROCESS: u32 = 2;
pub const CREATE_SUSPENDED: u32 = 4;
pub const CREATE_WAITABLE_TIMER_MANUAL_RESET: u32 = 1;
pub const CREATE_EVENT_MANUAL_RESET: u32 = 1;
pub const CREATE_EVENT_INITIAL_SET: u32 = 2;
pub const ENABLE_PROCESSED_INPUT: u32 = 1;
pub const ENABLE_LINE_INPUT: u32 = 2;
pub const ENABLE_ECHO_INPUT: u32 = 4;
pub const ENABLE_WINDOW_INPUT: u32 = 8;
pub const ENABLE_MOUSE_INPUT: u32 = 16;
pub const ENABLE_QUICK_EDIT_MODE: u32 = 64;
pub const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 512;
pub const SHIFT_PRESSED: u32 = 16;
pub const LEFT_CTRL_PRESSED: u32 = 8;
pub const LEFT_ALT_PRESSED: u32 = 2;
pub const ENHANCED_KEY: u32 = 256;
pub const KEY_EVENT: u32 = 1;
pub const MOUSE_EVENT: u32 = 2;
pub const WINDOW_BUFFER_SIZE_EVENT: u32 = 4;
pub const FOCUS_EVENT: u32 = 16;
pub const MOUSE_WHEELED: u32 = 4;
pub const MOUSE_MOVED: u32 = 1;
pub const STATUS_END_OF_FILE: u32 = 3221225489;
pub const STATUS_PIPE_BROKEN: u32 = 3221225803;
pub const STATUS_PIPE_DISCONNECTED: u32 = 3221225648;
pub const STATUS_CANCELLED: u32 = 3221225760;
pub const STATUS_BUFFER_OVERFLOW: u32 = 2147483653;
pub const STATUS_SHARING_VIOLATION: u32 = 3221225539;
pub const STATUS_DIRECTORY_NOT_EMPTY: u32 = 3221225729;
pub const STATUS_DISK_FULL: u32 = 3221225599;
pub const STATUS_BUFFER_TOO_SMALL: u32 = 3221225507;
pub const STATUS_UNWIND_CONSOLIDATE: u32 = 2147483689;
pub const STATUS_CONTROL_C_EXIT: u32 = 3221225786;
pub const ComputerNameNetBIOS: u32 = 0;
pub const ComputerNameDnsHostname: u32 = 1;
pub const ComputerNameDnsDomain: u32 = 2;
pub const ComputerNamePhysicalNetBIOS: u32 = 4;
pub const ComputerNamePhysicalDnsHostname: u32 = 5;
pub const ComputerNamePhysicalDnsDomain: u32 = 6;
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
pub const ERROR_NO_MORE_FILES: u32 = 18;
pub const ERROR_SHARING_VIOLATION: u32 = 32;
pub const ERROR_FILE_EXISTS: u32 = 80;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_DISK_FULL: u32 = 112;
pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
pub const ERROR_MOD_NOT_FOUND: u32 = 126;
pub const ERROR_PROC_NOT_FOUND: u32 = 127;
pub const ERROR_DIR_NOT_EMPTY: u32 = 145;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const ERROR_ENVVAR_NOT_FOUND: u32 = 203;
pub const ERROR_DIRECTORY: u32 = 267;
pub const ERROR_TIMEOUT: u32 = 1460;
pub const ERROR_INVALID_ADDRESS: u32 = 487;
pub const ERROR_NO_UNICODE_TRANSLATION: u32 = 1113;
pub const ERROR_FILE_INVALID: u32 = 1006;
pub const ERROR_REGISTRY_CORRUPT: u32 = 1015;
pub const ERROR_NOT_OWNER: u32 = 288;
pub const ERROR_TOO_MANY_POSTS: u32 = 298;
pub const ERROR_NEGATIVE_SEEK: u32 = 131;
pub const ERROR_PIPE_NOT_CONNECTED: u32 = 233;
pub const WAIT_IO_COMPLETION: u32 = 192;
pub const STATUS_PIPE_CLOSING: u32 = 3221225649;
pub const STATUS_PENDING: u32 = 259;
pub const STATUS_ACCESS_VIOLATION: u32 = 3221225477;
pub const PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY: u32 = 131079;
pub const KEY_READ: u32 = 131097;

/// Each interface: its name, its id, and its functions after IUnknown's: what each takes (p an address, f a number with a point, 4 or 8 bytes) and gives.
type Functions = &'static [(&'static str, &'static str, &'static str)];
pub static INTERFACES: &[(&str, Guid, Functions)] = &[
    ("IClassFactory", guid("00000001-0000-0000-C000-000000000046"), &[("CreateInstance", "ppp", "4"), ("LockServer", "4", "4")]),
    ("IMalloc", guid("00000002-0000-0000-C000-000000000046"), &[("Alloc", "p", "p"), ("Realloc", "pp", "p"), ("Free", "p", ""), ("GetSize", "p", "p"), ("DidAlloc", "p", "4"), ("HeapMinimize", "", "")]),
    ("IPropertyStore", guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), &[("GetCount", "p", "4"), ("GetAt", "4p", "4"), ("GetValue", "pp", "4"), ("SetValue", "pp", "4"), ("Commit", "", "4")]),
    ("IMMDeviceEnumerator", guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), &[("EnumAudioEndpoints", "44p", "4"), ("GetDefaultAudioEndpoint", "44p", "4"), ("GetDevice", "pp", "4"), ("RegisterEndpointNotificationCallback", "p", "4"), ("UnregisterEndpointNotificationCallback", "p", "4")]),
    ("IMMDeviceCollection", guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), &[("GetCount", "p", "4"), ("Item", "4p", "4")]),
    ("IMMDevice", guid("D666063F-1587-4E43-81F1-B948E807363F"), &[("Activate", "p4pp", "4"), ("OpenPropertyStore", "4p", "4"), ("GetId", "p", "4"), ("GetState", "p", "4")]),
    ("IMMEndpoint", guid("1BE09788-6894-4089-8586-9A2A6C265AC5"), &[("GetDataFlow", "p", "4")]),
    ("IMMNotificationClient", guid("7991EEC9-7E89-4D85-8390-6C703CEC60C0"), &[("OnDeviceStateChanged", "p4", "4"), ("OnDeviceAdded", "p", "4"), ("OnDeviceRemoved", "p", "4"), ("OnDefaultDeviceChanged", "44p", "4"), ("OnPropertyValueChanged", "pg", "4")]),
    ("IAudioClient", guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), &[("Initialize", "4488pp", "4"), ("GetBufferSize", "p", "4"), ("GetStreamLatency", "p", "4"), ("GetCurrentPadding", "p", "4"), ("IsFormatSupported", "4pp", "4"), ("GetMixFormat", "p", "4"), ("GetDevicePeriod", "pp", "4"), ("Start", "", "4"), ("Stop", "", "4"), ("Reset", "", "4"), ("SetEventHandle", "p", "4"), ("GetService", "pp", "4")]),
    ("IAudioClient2", guid("726778CD-F60A-4EDA-82DE-E47610CD78AA"), &[("Initialize", "4488pp", "4"), ("GetBufferSize", "p", "4"), ("GetStreamLatency", "p", "4"), ("GetCurrentPadding", "p", "4"), ("IsFormatSupported", "4pp", "4"), ("GetMixFormat", "p", "4"), ("GetDevicePeriod", "pp", "4"), ("Start", "", "4"), ("Stop", "", "4"), ("Reset", "", "4"), ("SetEventHandle", "p", "4"), ("GetService", "pp", "4"), ("IsOffloadCapable", "4p", "4"), ("SetClientProperties", "p", "4"), ("GetBufferSizeLimits", "p4pp", "4")]),
    ("IAudioClient3", guid("7ED4EE07-8E67-4CD4-8C1A-2B7A5987AD42"), &[("Initialize", "4488pp", "4"), ("GetBufferSize", "p", "4"), ("GetStreamLatency", "p", "4"), ("GetCurrentPadding", "p", "4"), ("IsFormatSupported", "4pp", "4"), ("GetMixFormat", "p", "4"), ("GetDevicePeriod", "pp", "4"), ("Start", "", "4"), ("Stop", "", "4"), ("Reset", "", "4"), ("SetEventHandle", "p", "4"), ("GetService", "pp", "4"), ("IsOffloadCapable", "4p", "4"), ("SetClientProperties", "p", "4"), ("GetBufferSizeLimits", "p4pp", "4"), ("GetSharedModeEnginePeriod", "ppppp", "4"), ("GetCurrentSharedModeEnginePeriod", "pp", "4"), ("InitializeSharedAudioStream", "44pp", "4")]),
    ("IAudioRenderClient", guid("F294ACFC-3146-4483-A7BF-ADDCA7C260E2"), &[("GetBuffer", "4p", "4"), ("ReleaseBuffer", "44", "4")]),
    ("IAudioCaptureClient", guid("C8ADBD64-E71E-48A0-A4DE-185C395CD317"), &[("GetBuffer", "ppppp", "4"), ("ReleaseBuffer", "4", "4"), ("GetNextPacketSize", "p", "4")]),
    ("IAudioClock", guid("CD63314F-3FBA-4A1B-812C-EF96358728E7"), &[("GetFrequency", "p", "4"), ("GetPosition", "pp", "4"), ("GetCharacteristics", "p", "4")]),
    ("IAudioClock2", guid("6F49FF73-6727-49AC-A008-D98CF5E70048"), &[("GetDevicePosition", "pp", "4")]),
    ("IAudioStreamVolume", guid("93014887-242D-4068-8A15-CF5E93B90FE3"), &[("GetChannelCount", "p", "4"), ("SetChannelVolume", "4f", "4"), ("GetChannelVolume", "4p", "4"), ("SetAllVolumes", "4p", "4"), ("GetAllVolumes", "4p", "4")]),
    ("IChannelAudioVolume", guid("1C158861-B533-4B30-B1CF-E853E51C59B8"), &[("GetChannelCount", "p", "4"), ("SetChannelVolume", "4fp", "4"), ("GetChannelVolume", "4p", "4"), ("SetAllVolumes", "4pp", "4"), ("GetAllVolumes", "4p", "4")]),
    ("ISimpleAudioVolume", guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), &[("SetMasterVolume", "fp", "4"), ("GetMasterVolume", "p", "4"), ("SetMute", "4p", "4"), ("GetMute", "p", "4")]),
    ("IAudioEndpointVolume", guid("5CDF2C82-841E-4546-9722-0CF74078229A"), &[("RegisterControlChangeNotify", "p", "4"), ("UnregisterControlChangeNotify", "p", "4"), ("GetChannelCount", "p", "4"), ("SetMasterVolumeLevel", "fp", "4"), ("SetMasterVolumeLevelScalar", "fp", "4"), ("GetMasterVolumeLevel", "p", "4"), ("GetMasterVolumeLevelScalar", "p", "4"), ("SetChannelVolumeLevel", "4fp", "4"), ("SetChannelVolumeLevelScalar", "4fp", "4"), ("GetChannelVolumeLevel", "4p", "4"), ("GetChannelVolumeLevelScalar", "4p", "4"), ("SetMute", "4p", "4"), ("GetMute", "p", "4"), ("GetVolumeStepInfo", "pp", "4"), ("VolumeStepUp", "p", "4"), ("VolumeStepDown", "p", "4"), ("QueryHardwareSupport", "p", "4"), ("GetVolumeRange", "ppp", "4")]),
    ("IAudioEndpointVolumeEx", guid("66E11784-F695-4F28-A505-A7080081A78F"), &[("RegisterControlChangeNotify", "p", "4"), ("UnregisterControlChangeNotify", "p", "4"), ("GetChannelCount", "p", "4"), ("SetMasterVolumeLevel", "fp", "4"), ("SetMasterVolumeLevelScalar", "fp", "4"), ("GetMasterVolumeLevel", "p", "4"), ("GetMasterVolumeLevelScalar", "p", "4"), ("SetChannelVolumeLevel", "4fp", "4"), ("SetChannelVolumeLevelScalar", "4fp", "4"), ("GetChannelVolumeLevel", "4p", "4"), ("GetChannelVolumeLevelScalar", "4p", "4"), ("SetMute", "4p", "4"), ("GetMute", "p", "4"), ("GetVolumeStepInfo", "pp", "4"), ("VolumeStepUp", "p", "4"), ("VolumeStepDown", "p", "4"), ("QueryHardwareSupport", "p", "4"), ("GetVolumeRange", "ppp", "4"), ("GetVolumeRangeChannel", "4ppp", "4")]),
    ("IAudioEndpointVolumeCallback", guid("657804FA-D6AD-4496-8A60-352752AF4F89"), &[("OnNotify", "p", "4")]),
    ("IAudioSessionControl", guid("F4B1A599-7266-4319-A8CA-E70ACB11E8CD"), &[("GetState", "p", "4"), ("GetDisplayName", "p", "4"), ("SetDisplayName", "pp", "4"), ("GetIconPath", "p", "4"), ("SetIconPath", "pp", "4"), ("GetGroupingParam", "p", "4"), ("SetGroupingParam", "pp", "4"), ("RegisterAudioSessionNotification", "p", "4"), ("UnregisterAudioSessionNotification", "p", "4")]),
    ("IAudioSessionControl2", guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), &[("GetState", "p", "4"), ("GetDisplayName", "p", "4"), ("SetDisplayName", "pp", "4"), ("GetIconPath", "p", "4"), ("SetIconPath", "pp", "4"), ("GetGroupingParam", "p", "4"), ("SetGroupingParam", "pp", "4"), ("RegisterAudioSessionNotification", "p", "4"), ("UnregisterAudioSessionNotification", "p", "4"), ("GetSessionIdentifier", "p", "4"), ("GetSessionInstanceIdentifier", "p", "4"), ("GetProcessId", "p", "4"), ("IsSystemSoundsSession", "", "4"), ("SetDuckingPreference", "4", "4")]),
    ("IAudioSessionEvents", guid("24918ACC-64B3-37C1-8CA9-74A66E9957A8"), &[("OnDisplayNameChanged", "pp", "4"), ("OnIconPathChanged", "pp", "4"), ("OnSimpleVolumeChanged", "f4p", "4"), ("OnChannelVolumeChanged", "4p4p", "4"), ("OnGroupingParamChanged", "pp", "4"), ("OnStateChanged", "4", "4"), ("OnSessionDisconnected", "4", "4")]),
    ("IAudioSessionManager", guid("BFA971F1-4D5E-40BB-935E-967039BFBEE4"), &[("GetAudioSessionControl", "p4p", "4"), ("GetSimpleAudioVolume", "p4p", "4")]),
    ("IAudioSessionManager2", guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), &[("GetAudioSessionControl", "p4p", "4"), ("GetSimpleAudioVolume", "p4p", "4"), ("GetSessionEnumerator", "p", "4"), ("RegisterSessionNotification", "p", "4"), ("UnregisterSessionNotification", "p", "4"), ("RegisterDuckNotification", "pp", "4"), ("UnregisterDuckNotification", "p", "4")]),
    ("IAudioSessionEnumerator", guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), &[("GetCount", "p", "4"), ("GetSession", "4p", "4")]),
    ("IDirectSound", guid("279AFA83-4981-11CE-A521-0020AF0BE560"), &[("CreateSoundBuffer", "ppp", "4"), ("GetCaps", "p", "4"), ("DuplicateSoundBuffer", "pp", "4"), ("SetCooperativeLevel", "p4", "4"), ("Compact", "", "4"), ("GetSpeakerConfig", "p", "4"), ("SetSpeakerConfig", "4", "4"), ("Initialize", "p", "4")]),
    ("IDirectSound8", guid("C50A7E93-F395-4834-9EF6-7FA99DE50966"), &[("CreateSoundBuffer", "ppp", "4"), ("GetCaps", "p", "4"), ("DuplicateSoundBuffer", "pp", "4"), ("SetCooperativeLevel", "p4", "4"), ("Compact", "", "4"), ("GetSpeakerConfig", "p", "4"), ("SetSpeakerConfig", "4", "4"), ("Initialize", "p", "4"), ("VerifyCertification", "p", "4")]),
    ("IDirectSoundBuffer", guid("279AFA85-4981-11CE-A521-0020AF0BE560"), &[("GetCaps", "p", "4"), ("GetCurrentPosition", "pp", "4"), ("GetFormat", "p4p", "4"), ("GetVolume", "p", "4"), ("GetPan", "p", "4"), ("GetFrequency", "p", "4"), ("GetStatus", "p", "4"), ("Initialize", "pp", "4"), ("Lock", "44pppp4", "4"), ("Play", "444", "4"), ("SetCurrentPosition", "4", "4"), ("SetFormat", "p", "4"), ("SetVolume", "4", "4"), ("SetPan", "4", "4"), ("SetFrequency", "4", "4"), ("Stop", "", "4"), ("Unlock", "p4p4", "4"), ("Restore", "", "4")]),
    ("IDirectSoundBuffer8", guid("6825A449-7524-4D82-920F-50E36AB3AB1E"), &[("GetCaps", "p", "4"), ("GetCurrentPosition", "pp", "4"), ("GetFormat", "p4p", "4"), ("GetVolume", "p", "4"), ("GetPan", "p", "4"), ("GetFrequency", "p", "4"), ("GetStatus", "p", "4"), ("Initialize", "pp", "4"), ("Lock", "44pppp4", "4"), ("Play", "444", "4"), ("SetCurrentPosition", "4", "4"), ("SetFormat", "p", "4"), ("SetVolume", "4", "4"), ("SetPan", "4", "4"), ("SetFrequency", "4", "4"), ("Stop", "", "4"), ("Unlock", "p4p4", "4"), ("Restore", "", "4"), ("SetFX", "4pp", "4"), ("AcquireResources", "44p", "4"), ("GetObjectInPath", "p4pp", "4")]),
    ("IDirectSoundNotify", guid("B0210783-89CD-11D0-AF08-00A0C925CD16"), &[("SetNotificationPositions", "4p", "4")]),
    ("IDirectSound3DBuffer", guid("279AFA86-4981-11CE-A521-0020AF0BE560"), &[("GetAllParameters", "p", "4"), ("GetConeAngles", "pp", "4"), ("GetConeOrientation", "p", "4"), ("GetConeOutsideVolume", "p", "4"), ("GetMaxDistance", "p", "4"), ("GetMinDistance", "p", "4"), ("GetMode", "p", "4"), ("GetPosition", "p", "4"), ("GetVelocity", "p", "4"), ("SetAllParameters", "p4", "4"), ("SetConeAngles", "444", "4"), ("SetConeOrientation", "fff4", "4"), ("SetConeOutsideVolume", "44", "4"), ("SetMaxDistance", "f4", "4"), ("SetMinDistance", "f4", "4"), ("SetMode", "44", "4"), ("SetPosition", "fff4", "4"), ("SetVelocity", "fff4", "4")]),
    ("IDirectSound3DListener", guid("279AFA84-4981-11CE-A521-0020AF0BE560"), &[("GetAllParameters", "p", "4"), ("GetDistanceFactor", "p", "4"), ("GetDopplerFactor", "p", "4"), ("GetOrientation", "pp", "4"), ("GetPosition", "p", "4"), ("GetRolloffFactor", "p", "4"), ("GetVelocity", "p", "4"), ("SetAllParameters", "p4", "4"), ("SetDistanceFactor", "f4", "4"), ("SetDopplerFactor", "f4", "4"), ("SetOrientation", "ffffff4", "4"), ("SetPosition", "fff4", "4"), ("SetRolloffFactor", "f4", "4"), ("SetVelocity", "fff4", "4"), ("CommitDeferredSettings", "", "4")]),
    ("IDirectSoundCapture", guid("B0210781-89CD-11D0-AF08-00A0C925CD16"), &[("CreateCaptureBuffer", "ppp", "4"), ("GetCaps", "p", "4"), ("Initialize", "p", "4")]),
    ("IDirectSoundCaptureBuffer", guid("B0210782-89CD-11D0-AF08-00A0C925CD16"), &[("GetCaps", "p", "4"), ("GetCurrentPosition", "pp", "4"), ("GetFormat", "p4p", "4"), ("GetStatus", "p", "4"), ("Initialize", "pp", "4"), ("Lock", "44pppp4", "4"), ("Start", "4", "4"), ("Stop", "", "4"), ("Unlock", "p4p4", "4")]),
    ("IDirectSoundCaptureBuffer8", guid("00990DF4-0DBB-4872-833E-6D303E80AEB6"), &[("GetCaps", "p", "4"), ("GetCurrentPosition", "pp", "4"), ("GetFormat", "p4p", "4"), ("GetStatus", "p", "4"), ("Initialize", "pp", "4"), ("Lock", "44pppp4", "4"), ("Start", "4", "4"), ("Stop", "", "4"), ("Unlock", "p4p4", "4"), ("GetObjectInPath", "p4pp", "4"), ("GetFXStatus", "4p", "4")]),
    ("IXAudio2", guid("2B02E3CF-2E0B-4EC3-BE45-1B2A3FE7210D"), &[("RegisterForCallbacks", "p", "4"), ("UnregisterForCallbacks", "p", ""), ("CreateSourceVoice", "pp4fppp", "4"), ("CreateSubmixVoice", "p4444pp", "4"), ("CreateMasteringVoice", "p444pp4", "4"), ("StartEngine", "", "4"), ("StopEngine", "", ""), ("CommitChanges", "4", "4"), ("GetPerformanceData", "p", ""), ("SetDebugConfiguration", "pp", "")]),
    ("IXAudio2Voice", guid("0"), &[("GetVoiceDetails", "p", ""), ("SetOutputVoices", "p", "4"), ("SetEffectChain", "p", "4"), ("EnableEffect", "44", "4"), ("DisableEffect", "44", "4"), ("GetEffectState", "4p", ""), ("SetEffectParameters", "4p44", "4"), ("GetEffectParameters", "4p4", "4"), ("SetFilterParameters", "p4", "4"), ("GetFilterParameters", "p", ""), ("SetOutputFilterParameters", "pp4", "4"), ("GetOutputFilterParameters", "pp", ""), ("SetVolume", "f4", "4"), ("GetVolume", "p", ""), ("SetChannelVolumes", "4p4", "4"), ("GetChannelVolumes", "4p", ""), ("SetOutputMatrix", "p44p4", "4"), ("GetOutputMatrix", "p44p", ""), ("DestroyVoice", "", "")]),
    ("IXAudio2SourceVoice", guid("0"), &[("GetVoiceDetails", "p", ""), ("SetOutputVoices", "p", "4"), ("SetEffectChain", "p", "4"), ("EnableEffect", "44", "4"), ("DisableEffect", "44", "4"), ("GetEffectState", "4p", ""), ("SetEffectParameters", "4p44", "4"), ("GetEffectParameters", "4p4", "4"), ("SetFilterParameters", "p4", "4"), ("GetFilterParameters", "p", ""), ("SetOutputFilterParameters", "pp4", "4"), ("GetOutputFilterParameters", "pp", ""), ("SetVolume", "f4", "4"), ("GetVolume", "p", ""), ("SetChannelVolumes", "4p4", "4"), ("GetChannelVolumes", "4p", ""), ("SetOutputMatrix", "p44p4", "4"), ("GetOutputMatrix", "p44p", ""), ("DestroyVoice", "", ""), ("Start", "44", "4"), ("Stop", "44", "4"), ("SubmitSourceBuffer", "pp", "4"), ("FlushSourceBuffers", "", "4"), ("Discontinuity", "", "4"), ("ExitLoop", "4", "4"), ("GetState", "p4", ""), ("SetFrequencyRatio", "f4", "4"), ("GetFrequencyRatio", "p", ""), ("SetSourceSampleRate", "4", "4")]),
    ("IXAudio2SubmixVoice", guid("0"), &[("GetVoiceDetails", "p", ""), ("SetOutputVoices", "p", "4"), ("SetEffectChain", "p", "4"), ("EnableEffect", "44", "4"), ("DisableEffect", "44", "4"), ("GetEffectState", "4p", ""), ("SetEffectParameters", "4p44", "4"), ("GetEffectParameters", "4p4", "4"), ("SetFilterParameters", "p4", "4"), ("GetFilterParameters", "p", ""), ("SetOutputFilterParameters", "pp4", "4"), ("GetOutputFilterParameters", "pp", ""), ("SetVolume", "f4", "4"), ("GetVolume", "p", ""), ("SetChannelVolumes", "4p4", "4"), ("GetChannelVolumes", "4p", ""), ("SetOutputMatrix", "p44p4", "4"), ("GetOutputMatrix", "p44p", ""), ("DestroyVoice", "", "")]),
    ("IXAudio2MasteringVoice", guid("0"), &[("GetVoiceDetails", "p", ""), ("SetOutputVoices", "p", "4"), ("SetEffectChain", "p", "4"), ("EnableEffect", "44", "4"), ("DisableEffect", "44", "4"), ("GetEffectState", "4p", ""), ("SetEffectParameters", "4p44", "4"), ("GetEffectParameters", "4p4", "4"), ("SetFilterParameters", "p4", "4"), ("GetFilterParameters", "p", ""), ("SetOutputFilterParameters", "pp4", "4"), ("GetOutputFilterParameters", "pp", ""), ("SetVolume", "f4", "4"), ("GetVolume", "p", ""), ("SetChannelVolumes", "4p4", "4"), ("GetChannelVolumes", "4p", ""), ("SetOutputMatrix", "p44p4", "4"), ("GetOutputMatrix", "p44p", ""), ("DestroyVoice", "", ""), ("GetChannelMask", "p", "4")]),
    ("IXAudio2VoiceCallback", guid("0"), &[("OnVoiceProcessingPassStart", "4", ""), ("OnVoiceProcessingPassEnd", "", ""), ("OnStreamEnd", "", ""), ("OnBufferStart", "p", ""), ("OnBufferEnd", "p", ""), ("OnLoopEnd", "p", ""), ("OnVoiceError", "p4", "")]),
    ("IXAudio2EngineCallback", guid("0"), &[("OnProcessingPassStart", "", ""), ("OnProcessingPassEnd", "", ""), ("OnCriticalError", "4", "")]),
    ("IXAPO", guid("A410B984-9839-4819-A0BE-2856AE6B3ADB"), &[("GetRegistrationProperties", "p", "4"), ("IsInputFormatSupported", "ppp", "4"), ("IsOutputFormatSupported", "ppp", "4"), ("Initialize", "p4", "4"), ("Reset", "", ""), ("LockForProcess", "4p4p", "4"), ("UnlockForProcess", "", ""), ("Process", "4p4p4", ""), ("CalcInputFrames", "4", "4"), ("CalcOutputFrames", "4", "4")]),
    ("IXAPOParameters", guid("26D95C66-80F2-499A-AD54-5AE7F01C6D98"), &[("SetParameters", "p4", ""), ("GetParameters", "p4", "")]),
    ("IDirectInput8A", guid("BF798030-483A-4DA2-AA99-5D64ED369700"), &[("CreateDevice", "ppp", "4"), ("EnumDevices", "4pp4", "4"), ("GetDeviceStatus", "p", "4"), ("RunControlPanel", "p4", "4"), ("Initialize", "p4", "4"), ("FindDevice", "ppp", "4"), ("EnumDevicesBySemantics", "pppp4", "4"), ("ConfigureDevices", "pp4p", "4")]),
    ("IDirectInput8W", guid("BF798031-483A-4DA2-AA99-5D64ED369700"), &[("CreateDevice", "ppp", "4"), ("EnumDevices", "4pp4", "4"), ("GetDeviceStatus", "p", "4"), ("RunControlPanel", "p4", "4"), ("Initialize", "p4", "4"), ("FindDevice", "ppp", "4"), ("EnumDevicesBySemantics", "pppp4", "4"), ("ConfigureDevices", "pp4p", "4")]),
    ("IDirectInputDevice8A", guid("54D41080-DC15-4833-A41B-748F73A38179"), &[("GetCapabilities", "p", "4"), ("EnumObjects", "pp4", "4"), ("GetProperty", "pp", "4"), ("SetProperty", "pp", "4"), ("Acquire", "", "4"), ("Unacquire", "", "4"), ("GetDeviceState", "4p", "4"), ("GetDeviceData", "4pp4", "4"), ("SetDataFormat", "p", "4"), ("SetEventNotification", "p", "4"), ("SetCooperativeLevel", "p4", "4"), ("GetObjectInfo", "p44", "4"), ("GetDeviceInfo", "p", "4"), ("RunControlPanel", "p4", "4"), ("Initialize", "p4p", "4"), ("CreateEffect", "pppp", "4"), ("EnumEffects", "pp4", "4"), ("GetEffectInfo", "pp", "4"), ("GetForceFeedbackState", "p", "4"), ("SendForceFeedbackCommand", "4", "4"), ("EnumCreatedEffectObjects", "pp4", "4"), ("Escape", "p", "4"), ("Poll", "", "4"), ("SendDeviceData", "4pp4", "4"), ("EnumEffectsInFile", "ppp4", "4"), ("WriteEffectToFile", "p4p4", "4"), ("BuildActionMap", "pp4", "4"), ("SetActionMap", "pp4", "4"), ("GetImageInfo", "p", "4")]),
    ("IDirectInputDevice8W", guid("54D41081-DC15-4833-A41B-748F73A38179"), &[("GetCapabilities", "p", "4"), ("EnumObjects", "pp4", "4"), ("GetProperty", "pp", "4"), ("SetProperty", "pp", "4"), ("Acquire", "", "4"), ("Unacquire", "", "4"), ("GetDeviceState", "4p", "4"), ("GetDeviceData", "4pp4", "4"), ("SetDataFormat", "p", "4"), ("SetEventNotification", "p", "4"), ("SetCooperativeLevel", "p4", "4"), ("GetObjectInfo", "p44", "4"), ("GetDeviceInfo", "p", "4"), ("RunControlPanel", "p4", "4"), ("Initialize", "p4p", "4"), ("CreateEffect", "pppp", "4"), ("EnumEffects", "pp4", "4"), ("GetEffectInfo", "pp", "4"), ("GetForceFeedbackState", "p", "4"), ("SendForceFeedbackCommand", "4", "4"), ("EnumCreatedEffectObjects", "pp4", "4"), ("Escape", "p", "4"), ("Poll", "", "4"), ("SendDeviceData", "4pp4", "4"), ("EnumEffectsInFile", "ppp4", "4"), ("WriteEffectToFile", "p4p4", "4"), ("BuildActionMap", "pp4", "4"), ("SetActionMap", "pp4", "4"), ("GetImageInfo", "p", "4")]),
    ("IShellLinkW", guid("000214F9-0000-0000-C000-000000000046"), &[("GetPath", "p4p4", "4"), ("GetIDList", "p", "4"), ("SetIDList", "p", "4"), ("GetDescription", "p4", "4"), ("SetDescription", "p", "4"), ("GetWorkingDirectory", "p4", "4"), ("SetWorkingDirectory", "p", "4"), ("GetArguments", "p4", "4"), ("SetArguments", "p", "4"), ("GetHotkey", "p", "4"), ("SetHotkey", "4", "4"), ("GetShowCmd", "p", "4"), ("SetShowCmd", "4", "4"), ("GetIconLocation", "p4p", "4"), ("SetIconLocation", "p4", "4"), ("SetRelativePath", "p4", "4"), ("Resolve", "p4", "4"), ("SetPath", "p", "4")]),
    ("IShellLinkA", guid("000214EE-0000-0000-C000-000000000046"), &[("GetPath", "p4p4", "4"), ("GetIDList", "p", "4"), ("SetIDList", "p", "4"), ("GetDescription", "p4", "4"), ("SetDescription", "p", "4"), ("GetWorkingDirectory", "p4", "4"), ("SetWorkingDirectory", "p", "4"), ("GetArguments", "p4", "4"), ("SetArguments", "p", "4"), ("GetHotkey", "p", "4"), ("SetHotkey", "4", "4"), ("GetShowCmd", "p", "4"), ("SetShowCmd", "4", "4"), ("GetIconLocation", "p4p", "4"), ("SetIconLocation", "p4", "4"), ("SetRelativePath", "p4", "4"), ("Resolve", "p4", "4"), ("SetPath", "p", "4")]),
    ("IPersistFile", guid("0000010B-0000-0000-C000-000000000046"), &[("GetClassID", "p", "4"), ("IsDirty", "", "4"), ("Load", "p4", "4"), ("Save", "p4", "4"), ("SaveCompleted", "p", "4"), ("GetCurFile", "p", "4")]),
    ("IPersist", guid("0000010C-0000-0000-C000-000000000046"), &[("GetClassID", "p", "4")]),
    ("IDataObject", guid("0000010E-0000-0000-C000-000000000046"), &[("GetData", "pp", "4"), ("GetDataHere", "pp", "4"), ("QueryGetData", "p", "4"), ("GetCanonicalFormatEtc", "pp", "4"), ("SetData", "pp4", "4"), ("EnumFormatEtc", "4p", "4"), ("DAdvise", "p4pp", "4"), ("DUnadvise", "4", "4"), ("EnumDAdvise", "p", "4")]),
    ("IEnumFORMATETC", guid("00000103-0000-0000-C000-000000000046"), &[("Next", "4pp", "4"), ("Skip", "4", "4"), ("Reset", "", "4"), ("Clone", "p", "4")]),
];

pub const IID_IClassFactory: Guid = guid("00000001-0000-0000-C000-000000000046");
pub const IID_IMalloc: Guid = guid("00000002-0000-0000-C000-000000000046");
pub const IID_IPropertyStore: Guid = guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99");
pub const IID_IMMDeviceEnumerator: Guid = guid("A95664D2-9614-4F35-A746-DE8DB63617E6");
pub const IID_IMMDeviceCollection: Guid = guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E");
pub const IID_IMMDevice: Guid = guid("D666063F-1587-4E43-81F1-B948E807363F");
pub const IID_IMMEndpoint: Guid = guid("1BE09788-6894-4089-8586-9A2A6C265AC5");
pub const IID_IMMNotificationClient: Guid = guid("7991EEC9-7E89-4D85-8390-6C703CEC60C0");
pub const IID_IAudioClient: Guid = guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2");
pub const IID_IAudioClient2: Guid = guid("726778CD-F60A-4EDA-82DE-E47610CD78AA");
pub const IID_IAudioClient3: Guid = guid("7ED4EE07-8E67-4CD4-8C1A-2B7A5987AD42");
pub const IID_IAudioRenderClient: Guid = guid("F294ACFC-3146-4483-A7BF-ADDCA7C260E2");
pub const IID_IAudioCaptureClient: Guid = guid("C8ADBD64-E71E-48A0-A4DE-185C395CD317");
pub const IID_IAudioClock: Guid = guid("CD63314F-3FBA-4A1B-812C-EF96358728E7");
pub const IID_IAudioClock2: Guid = guid("6F49FF73-6727-49AC-A008-D98CF5E70048");
pub const IID_IAudioStreamVolume: Guid = guid("93014887-242D-4068-8A15-CF5E93B90FE3");
pub const IID_IChannelAudioVolume: Guid = guid("1C158861-B533-4B30-B1CF-E853E51C59B8");
pub const IID_ISimpleAudioVolume: Guid = guid("87CE5498-68D6-44E5-9215-6DA47EF883D8");
pub const IID_IAudioEndpointVolume: Guid = guid("5CDF2C82-841E-4546-9722-0CF74078229A");
pub const IID_IAudioEndpointVolumeEx: Guid = guid("66E11784-F695-4F28-A505-A7080081A78F");
pub const IID_IAudioEndpointVolumeCallback: Guid = guid("657804FA-D6AD-4496-8A60-352752AF4F89");
pub const IID_IAudioSessionControl: Guid = guid("F4B1A599-7266-4319-A8CA-E70ACB11E8CD");
pub const IID_IAudioSessionControl2: Guid = guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D");
pub const IID_IAudioSessionEvents: Guid = guid("24918ACC-64B3-37C1-8CA9-74A66E9957A8");
pub const IID_IAudioSessionManager: Guid = guid("BFA971F1-4D5E-40BB-935E-967039BFBEE4");
pub const IID_IAudioSessionManager2: Guid = guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F");
pub const IID_IAudioSessionEnumerator: Guid = guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8");
pub const IID_IDirectSound: Guid = guid("279AFA83-4981-11CE-A521-0020AF0BE560");
pub const IID_IDirectSound8: Guid = guid("C50A7E93-F395-4834-9EF6-7FA99DE50966");
pub const IID_IDirectSoundBuffer: Guid = guid("279AFA85-4981-11CE-A521-0020AF0BE560");
pub const IID_IDirectSoundBuffer8: Guid = guid("6825A449-7524-4D82-920F-50E36AB3AB1E");
pub const IID_IDirectSoundNotify: Guid = guid("B0210783-89CD-11D0-AF08-00A0C925CD16");
pub const IID_IDirectSound3DBuffer: Guid = guid("279AFA86-4981-11CE-A521-0020AF0BE560");
pub const IID_IDirectSound3DListener: Guid = guid("279AFA84-4981-11CE-A521-0020AF0BE560");
pub const IID_IDirectSoundCapture: Guid = guid("B0210781-89CD-11D0-AF08-00A0C925CD16");
pub const IID_IDirectSoundCaptureBuffer: Guid = guid("B0210782-89CD-11D0-AF08-00A0C925CD16");
pub const IID_IDirectSoundCaptureBuffer8: Guid = guid("00990DF4-0DBB-4872-833E-6D303E80AEB6");
pub const IID_IXAudio2: Guid = guid("2B02E3CF-2E0B-4EC3-BE45-1B2A3FE7210D");
pub const IID_IXAPO: Guid = guid("A410B984-9839-4819-A0BE-2856AE6B3ADB");
pub const IID_IXAPOParameters: Guid = guid("26D95C66-80F2-499A-AD54-5AE7F01C6D98");
pub const IID_IDirectInput8A: Guid = guid("BF798030-483A-4DA2-AA99-5D64ED369700");
pub const IID_IDirectInput8W: Guid = guid("BF798031-483A-4DA2-AA99-5D64ED369700");
pub const IID_IDirectInputDevice8A: Guid = guid("54D41080-DC15-4833-A41B-748F73A38179");
pub const IID_IDirectInputDevice8W: Guid = guid("54D41081-DC15-4833-A41B-748F73A38179");
pub const IID_IShellLinkW: Guid = guid("000214F9-0000-0000-C000-000000000046");
pub const IID_IShellLinkA: Guid = guid("000214EE-0000-0000-C000-000000000046");
pub const IID_IPersistFile: Guid = guid("0000010B-0000-0000-C000-000000000046");
pub const IID_IPersist: Guid = guid("0000010C-0000-0000-C000-000000000046");
pub const IID_IDataObject: Guid = guid("0000010E-0000-0000-C000-000000000046");
pub const IID_IEnumFORMATETC: Guid = guid("00000103-0000-0000-C000-000000000046");

/// Where a function of the program's objects is in its list.
pub mod at {
    pub const IMMNotificationClient_OnDeviceStateChanged: usize = 3;
    pub const IMMNotificationClient_OnDeviceAdded: usize = 4;
    pub const IMMNotificationClient_OnDeviceRemoved: usize = 5;
    pub const IMMNotificationClient_OnDefaultDeviceChanged: usize = 6;
    pub const IMMNotificationClient_OnPropertyValueChanged: usize = 7;
    pub const IAudioEndpointVolumeCallback_OnNotify: usize = 3;
    pub const IAudioSessionEvents_OnDisplayNameChanged: usize = 3;
    pub const IAudioSessionEvents_OnIconPathChanged: usize = 4;
    pub const IAudioSessionEvents_OnSimpleVolumeChanged: usize = 5;
    pub const IAudioSessionEvents_OnChannelVolumeChanged: usize = 6;
    pub const IAudioSessionEvents_OnGroupingParamChanged: usize = 7;
    pub const IAudioSessionEvents_OnStateChanged: usize = 8;
    pub const IAudioSessionEvents_OnSessionDisconnected: usize = 9;
    pub const IXAudio2VoiceCallback_OnVoiceProcessingPassStart: usize = 0;
    pub const IXAudio2VoiceCallback_OnVoiceProcessingPassEnd: usize = 1;
    pub const IXAudio2VoiceCallback_OnStreamEnd: usize = 2;
    pub const IXAudio2VoiceCallback_OnBufferStart: usize = 3;
    pub const IXAudio2VoiceCallback_OnBufferEnd: usize = 4;
    pub const IXAudio2VoiceCallback_OnLoopEnd: usize = 5;
    pub const IXAudio2VoiceCallback_OnVoiceError: usize = 6;
    pub const IXAudio2EngineCallback_OnProcessingPassStart: usize = 0;
    pub const IXAudio2EngineCallback_OnProcessingPassEnd: usize = 1;
    pub const IXAudio2EngineCallback_OnCriticalError: usize = 2;
    pub const IXAPO_GetRegistrationProperties: usize = 3;
    pub const IXAPO_IsInputFormatSupported: usize = 4;
    pub const IXAPO_IsOutputFormatSupported: usize = 5;
    pub const IXAPO_Initialize: usize = 6;
    pub const IXAPO_Reset: usize = 7;
    pub const IXAPO_LockForProcess: usize = 8;
    pub const IXAPO_UnlockForProcess: usize = 9;
    pub const IXAPO_Process: usize = 10;
    pub const IXAPO_CalcInputFrames: usize = 11;
    pub const IXAPO_CalcOutputFrames: usize = 12;
    pub const IXAPOParameters_SetParameters: usize = 3;
    pub const IXAPOParameters_GetParameters: usize = 4;
    pub const IClassFactory_CreateInstance: usize = 3;
    pub const IClassFactory_LockServer: usize = 4;
}

/// Each struct: how long it is in a 64 and in a 32 bit program, and where each of its parts is.
type Parts = &'static [(&'static str, usize, usize)];
pub static STRUCTS: &[(&str, usize, usize, Parts)] = &[
    ("WAVEFORMATEX", 18, 18, &[("wFormatTag", 0, 0), ("nChannels", 2, 2), ("nSamplesPerSec", 4, 4), ("nAvgBytesPerSec", 8, 8), ("nBlockAlign", 12, 12), ("wBitsPerSample", 14, 14), ("cbSize", 16, 16)]),
    ("WAVEFORMATEXTENSIBLE", 40, 40, &[("Format", 0, 0), ("Samples", 18, 18), ("dwChannelMask", 20, 20), ("SubFormat", 24, 24)]),
    ("WAVEHDR", 48, 32, &[("lpData", 0, 0), ("dwBufferLength", 8, 4), ("dwBytesRecorded", 12, 8), ("dwUser", 16, 12), ("dwFlags", 24, 16), ("dwLoops", 28, 20), ("lpNext", 32, 24), ("reserved", 40, 28)]),
    ("MMTIME", 12, 12, &[("wType", 0, 0), ("u", 4, 4)]),
    ("WAVEOUTCAPSA", 52, 52, &[("wMid", 0, 0), ("wPid", 2, 2), ("vDriverVersion", 4, 4), ("szPname", 8, 8), ("dwFormats", 40, 40), ("wChannels", 44, 44), ("wReserved1", 46, 46), ("dwSupport", 48, 48)]),
    ("WAVEOUTCAPSW", 84, 84, &[("wMid", 0, 0), ("wPid", 2, 2), ("vDriverVersion", 4, 4), ("szPname", 8, 8), ("dwFormats", 72, 72), ("wChannels", 76, 76), ("wReserved1", 78, 78), ("dwSupport", 80, 80)]),
    ("WAVEINCAPSA", 48, 48, &[("wMid", 0, 0), ("wPid", 2, 2), ("vDriverVersion", 4, 4), ("szPname", 8, 8), ("dwFormats", 40, 40), ("wChannels", 44, 44), ("wReserved1", 46, 46)]),
    ("WAVEINCAPSW", 80, 80, &[("wMid", 0, 0), ("wPid", 2, 2), ("vDriverVersion", 4, 4), ("szPname", 8, 8), ("dwFormats", 72, 72), ("wChannels", 76, 76), ("wReserved1", 78, 78)]),
    ("MMIOINFO", 100, 72, &[("dwFlags", 0, 0), ("fccIOProc", 4, 4), ("pIOProc", 8, 8), ("wErrorRet", 16, 12), ("htask", 20, 16), ("cchBuffer", 28, 20), ("pchBuffer", 32, 24), ("pchNext", 40, 28), ("pchEndRead", 48, 32), ("pchEndWrite", 56, 36), ("lBufOffset", 64, 40), ("lDiskOffset", 68, 44), ("adwInfo", 72, 48), ("dwReserved1", 84, 60), ("dwReserved2", 88, 64), ("hmmio", 92, 68)]),
    ("MMCKINFO", 20, 20, &[("ckid", 0, 0), ("cksize", 4, 4), ("fccType", 8, 8), ("dwDataOffset", 12, 12), ("dwFlags", 16, 16)]),
    ("JOYINFO", 16, 16, &[("wXpos", 0, 0), ("wYpos", 4, 4), ("wZpos", 8, 8), ("wButtons", 12, 12)]),
    ("JOYINFOEX", 52, 52, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwXpos", 8, 8), ("dwYpos", 12, 12), ("dwZpos", 16, 16), ("dwRpos", 20, 20), ("dwUpos", 24, 24), ("dwVpos", 28, 28), ("dwButtons", 32, 32), ("dwButtonNumber", 36, 36), ("dwPOV", 40, 40), ("dwReserved1", 44, 44), ("dwReserved2", 48, 48)]),
    ("JOYCAPSA", 404, 404, &[("wMid", 0, 0), ("wPid", 2, 2), ("szPname", 4, 4), ("wXmin", 36, 36), ("wXmax", 40, 40), ("wYmin", 44, 44), ("wYmax", 48, 48), ("wZmin", 52, 52), ("wZmax", 56, 56), ("wNumButtons", 60, 60), ("wPeriodMin", 64, 64), ("wPeriodMax", 68, 68), ("wRmin", 72, 72), ("wRmax", 76, 76), ("wUmin", 80, 80), ("wUmax", 84, 84), ("wVmin", 88, 88), ("wVmax", 92, 92), ("wCaps", 96, 96), ("wMaxAxes", 100, 100), ("wNumAxes", 104, 104), ("wMaxButtons", 108, 108), ("szRegKey", 112, 112), ("szOEMVxD", 144, 144)]),
    ("JOYCAPSW", 728, 728, &[("wMid", 0, 0), ("wPid", 2, 2), ("szPname", 4, 4), ("wXmin", 68, 68), ("wXmax", 72, 72), ("wYmin", 76, 76), ("wYmax", 80, 80), ("wZmin", 84, 84), ("wZmax", 88, 88), ("wNumButtons", 92, 92), ("wPeriodMin", 96, 96), ("wPeriodMax", 100, 100), ("wRmin", 104, 104), ("wRmax", 108, 108), ("wUmin", 112, 112), ("wUmax", 116, 116), ("wVmin", 120, 120), ("wVmax", 124, 124), ("wCaps", 128, 128), ("wMaxAxes", 132, 132), ("wNumAxes", 136, 136), ("wMaxButtons", 140, 140), ("szRegKey", 144, 144), ("szOEMVxD", 208, 208)]),
    ("TIMECAPS", 8, 8, &[("wPeriodMin", 0, 0), ("wPeriodMax", 4, 4)]),
    ("AUDIO_VOLUME_NOTIFICATION_DATA", 32, 32, &[("guidEventContext", 0, 0), ("bMuted", 16, 16), ("fMasterVolume", 20, 20), ("nChannels", 24, 24), ("afChannelVolumes", 28, 28)]),
    ("AudioClientProperties", 16, 16, &[("cbSize", 0, 0), ("bIsOffload", 4, 4), ("eCategory", 8, 8), ("Options", 12, 12)]),
    ("DSBUFFERDESC", 40, 36, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwBufferBytes", 8, 8), ("dwReserved", 12, 12), ("lpwfxFormat", 16, 16), ("guid3DAlgorithm", 24, 20)]),
    ("DSCAPS", 96, 96, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwMinSecondarySampleRate", 8, 8), ("dwMaxSecondarySampleRate", 12, 12), ("dwPrimaryBuffers", 16, 16), ("dwMaxHwMixingAllBuffers", 20, 20), ("dwMaxHwMixingStaticBuffers", 24, 24), ("dwMaxHwMixingStreamingBuffers", 28, 28), ("dwFreeHwMixingAllBuffers", 32, 32), ("dwFreeHwMixingStaticBuffers", 36, 36), ("dwFreeHwMixingStreamingBuffers", 40, 40), ("dwMaxHw3DAllBuffers", 44, 44), ("dwMaxHw3DStaticBuffers", 48, 48), ("dwMaxHw3DStreamingBuffers", 52, 52), ("dwFreeHw3DAllBuffers", 56, 56), ("dwFreeHw3DStaticBuffers", 60, 60), ("dwFreeHw3DStreamingBuffers", 64, 64), ("dwTotalHwMemBytes", 68, 68), ("dwFreeHwMemBytes", 72, 72), ("dwMaxContigFreeHwMemBytes", 76, 76), ("dwUnlockTransferRateHwBuffers", 80, 80), ("dwPlayCpuOverheadSwBuffers", 84, 84), ("dwReserved1", 88, 88), ("dwReserved2", 92, 92)]),
    ("DSBCAPS", 20, 20, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwBufferBytes", 8, 8), ("dwUnlockTransferRate", 12, 12), ("dwPlayCpuOverhead", 16, 16)]),
    ("DSBPOSITIONNOTIFY", 16, 8, &[("dwOffset", 0, 0), ("hEventNotify", 8, 4)]),
    ("DS3DBUFFER", 64, 64, &[("dwSize", 0, 0), ("vPosition", 4, 4), ("vVelocity", 16, 16), ("dwInsideConeAngle", 28, 28), ("dwOutsideConeAngle", 32, 32), ("vConeOrientation", 36, 36), ("lConeOutsideVolume", 48, 48), ("flMinDistance", 52, 52), ("flMaxDistance", 56, 56), ("dwMode", 60, 60)]),
    ("DS3DLISTENER", 64, 64, &[("dwSize", 0, 0), ("vPosition", 4, 4), ("vVelocity", 16, 16), ("vOrientFront", 28, 28), ("vOrientTop", 40, 40), ("flDistanceFactor", 52, 52), ("flRolloffFactor", 56, 56), ("flDopplerFactor", 60, 60)]),
    ("DSCBUFFERDESC", 40, 28, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwBufferBytes", 8, 8), ("dwReserved", 12, 12), ("lpwfxFormat", 16, 16), ("dwFXCount", 24, 20), ("lpDSCFXDesc", 32, 24)]),
    ("DSCCAPS", 16, 16, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwFormats", 8, 8), ("dwChannels", 12, 12)]),
    ("DSCBCAPS", 16, 16, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwBufferBytes", 8, 8), ("dwReserved", 12, 12)]),
    ("XAUDIO2_VOICE_DETAILS", 16, 16, &[("CreationFlags", 0, 0), ("ActiveFlags", 4, 4), ("InputChannels", 8, 8), ("InputSampleRate", 12, 12)]),
    ("XAUDIO2_SEND_DESCRIPTOR", 12, 8, &[("Flags", 0, 0), ("pOutputVoice", 4, 4)]),
    ("XAUDIO2_VOICE_SENDS", 12, 8, &[("SendCount", 0, 0), ("pSends", 4, 4)]),
    ("XAUDIO2_EFFECT_DESCRIPTOR", 16, 12, &[("pEffect", 0, 0), ("InitialState", 8, 4), ("OutputChannels", 12, 8)]),
    ("XAUDIO2_EFFECT_CHAIN", 12, 8, &[("EffectCount", 0, 0), ("pEffectDescriptors", 4, 4)]),
    ("DIDEVICEOBJECTINSTANCEA", 316, 316, &[("dwSize", 0, 0), ("guidType", 4, 4), ("dwOfs", 20, 20), ("dwType", 24, 24), ("dwFlags", 28, 28), ("tszName", 32, 32), ("dwFFMaxForce", 292, 292), ("dwFFForceResolution", 296, 296), ("wCollectionNumber", 300, 300), ("wDesignatorIndex", 302, 302), ("wUsagePage", 304, 304), ("wUsage", 306, 306), ("dwDimension", 308, 308), ("wExponent", 312, 312), ("wReportId", 314, 314)]),
    ("DIDEVICEOBJECTINSTANCEW", 576, 576, &[("dwSize", 0, 0), ("guidType", 4, 4), ("dwOfs", 20, 20), ("dwType", 24, 24), ("dwFlags", 28, 28), ("tszName", 32, 32), ("dwFFMaxForce", 552, 552), ("dwFFForceResolution", 556, 556), ("wCollectionNumber", 560, 560), ("wDesignatorIndex", 562, 562), ("wUsagePage", 564, 564), ("wUsage", 566, 566), ("dwDimension", 568, 568), ("wExponent", 572, 572), ("wReportId", 574, 574)]),
    ("DIDEVICEINSTANCEA", 580, 580, &[("dwSize", 0, 0), ("guidInstance", 4, 4), ("guidProduct", 20, 20), ("dwDevType", 36, 36), ("tszInstanceName", 40, 40), ("tszProductName", 300, 300), ("guidFFDriver", 560, 560), ("wUsagePage", 576, 576), ("wUsage", 578, 578)]),
    ("DIDEVICEINSTANCEW", 1100, 1100, &[("dwSize", 0, 0), ("guidInstance", 4, 4), ("guidProduct", 20, 20), ("dwDevType", 36, 36), ("tszInstanceName", 40, 40), ("tszProductName", 560, 560), ("guidFFDriver", 1080, 1080), ("wUsagePage", 1096, 1096), ("wUsage", 1098, 1098)]),
    ("DIDEVCAPS", 44, 44, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwDevType", 8, 8), ("dwAxes", 12, 12), ("dwButtons", 16, 16), ("dwPOVs", 20, 20), ("dwFFSamplePeriod", 24, 24), ("dwFFMinTimeResolution", 28, 28), ("dwFirmwareRevision", 32, 32), ("dwHardwareRevision", 36, 36), ("dwFFDriverVersion", 40, 40)]),
    ("DIDEVCAPS_DX3", 24, 24, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwDevType", 8, 8), ("dwAxes", 12, 12), ("dwButtons", 16, 16), ("dwPOVs", 20, 20)]),
    ("DIDEVICEOBJECTINSTANCE_DX3A", 292, 292, &[("dwSize", 0, 0), ("guidType", 4, 4), ("dwOfs", 20, 20), ("dwType", 24, 24), ("dwFlags", 28, 28), ("tszName", 32, 32)]),
    ("DIDEVICEOBJECTINSTANCE_DX3W", 552, 552, &[("dwSize", 0, 0), ("guidType", 4, 4), ("dwOfs", 20, 20), ("dwType", 24, 24), ("dwFlags", 28, 28), ("tszName", 32, 32)]),
    ("DIDEVICEINSTANCE_DX3A", 560, 560, &[("dwSize", 0, 0), ("guidInstance", 4, 4), ("guidProduct", 20, 20), ("dwDevType", 36, 36), ("tszInstanceName", 40, 40), ("tszProductName", 300, 300)]),
    ("DIDEVICEINSTANCE_DX3W", 1080, 1080, &[("dwSize", 0, 0), ("guidInstance", 4, 4), ("guidProduct", 20, 20), ("dwDevType", 36, 36), ("tszInstanceName", 40, 40), ("tszProductName", 560, 560)]),
    ("DIDATAFORMAT", 32, 24, &[("dwSize", 0, 0), ("dwObjSize", 4, 4), ("dwFlags", 8, 8), ("dwDataSize", 12, 12), ("dwNumObjs", 16, 16), ("rgodf", 24, 20)]),
    ("DIOBJECTDATAFORMAT", 24, 16, &[("pguid", 0, 0), ("dwOfs", 8, 4), ("dwType", 12, 8), ("dwFlags", 16, 12)]),
    ("DIDEVICEOBJECTDATA", 24, 20, &[("dwOfs", 0, 0), ("dwData", 4, 4), ("dwTimeStamp", 8, 8), ("dwSequence", 12, 12), ("uAppData", 16, 16)]),
    ("DIPROPHEADER", 16, 16, &[("dwSize", 0, 0), ("dwHeaderSize", 4, 4), ("dwObj", 8, 8), ("dwHow", 12, 12)]),
    ("DIPROPDWORD", 20, 20, &[("diph", 0, 0), ("dwData", 16, 16)]),
    ("DIPROPRANGE", 24, 24, &[("diph", 0, 0), ("lMin", 16, 16), ("lMax", 20, 20)]),
    ("DIPROPPOINTER", 24, 20, &[("diph", 0, 0), ("uData", 16, 16)]),
    ("DIPROPSTRING", 536, 536, &[("diph", 0, 0), ("wsz", 16, 16)]),
    ("XINPUT_GAMEPAD", 12, 12, &[("wButtons", 0, 0), ("bLeftTrigger", 2, 2), ("bRightTrigger", 3, 3), ("sThumbLX", 4, 4), ("sThumbLY", 6, 6), ("sThumbRX", 8, 8), ("sThumbRY", 10, 10)]),
    ("XINPUT_STATE", 16, 16, &[("dwPacketNumber", 0, 0), ("Gamepad", 4, 4)]),
    ("XINPUT_VIBRATION", 4, 4, &[("wLeftMotorSpeed", 0, 0), ("wRightMotorSpeed", 2, 2)]),
    ("XINPUT_CAPABILITIES", 20, 20, &[("Type", 0, 0), ("SubType", 1, 1), ("Flags", 2, 2), ("Gamepad", 4, 4), ("Vibration", 16, 16)]),
    ("XINPUT_BATTERY_INFORMATION", 2, 2, &[("BatteryType", 0, 0), ("BatteryLevel", 1, 1)]),
    ("XINPUT_KEYSTROKE", 8, 8, &[("VirtualKey", 0, 0), ("Unicode", 2, 2), ("Flags", 4, 4), ("UserIndex", 6, 6), ("HidCode", 7, 7)]),
    ("SAFEARRAYBOUND", 8, 8, &[("cElements", 0, 0), ("lLbound", 4, 4)]),
    ("SAFEARRAY", 32, 24, &[("cDims", 0, 0), ("fFeatures", 2, 2), ("cbElements", 4, 4), ("cLocks", 8, 8), ("pvData", 16, 12), ("rgsabound", 24, 16)]),
    ("MULTI_QI", 24, 12, &[("pIID", 0, 0), ("pItf", 8, 4), ("hr", 16, 8)]),
    ("D3DKMT_CREATEDCFROMMEMORY", 56, 36, &[("pMemory", 0, 0), ("Format", 8, 4), ("Width", 12, 8), ("Height", 16, 12), ("Pitch", 20, 16), ("hDeviceDc", 24, 20), ("pColorTable", 32, 24), ("hDc", 40, 28), ("hBitmap", 48, 32)]),
    ("D3DKMT_DESTROYDCFROMMEMORY", 16, 8, &[("hDc", 0, 0), ("hBitmap", 8, 4)]),
    ("RAWINPUT", 48, 40, &[("header", 0, 0), ("data", 24, 16)]),
    ("RAWINPUTHEADER", 24, 16, &[("dwType", 0, 0), ("dwSize", 4, 4), ("hDevice", 8, 8), ("wParam", 16, 12)]),
    ("RAWMOUSE", 24, 24, &[("usFlags", 0, 0), ("Anonymous", 4, 4), ("ulRawButtons", 8, 8), ("lLastX", 12, 12), ("lLastY", 16, 16), ("ulExtraInformation", 20, 20)]),
    ("RAWMOUSE_0_0", 4, 4, &[("usButtonFlags", 0, 0), ("usButtonData", 2, 2)]),
    ("RAWKEYBOARD", 16, 16, &[("MakeCode", 0, 0), ("Flags", 2, 2), ("Reserved", 4, 4), ("VKey", 6, 6), ("Message", 8, 8), ("ExtraInformation", 12, 12)]),
    ("RAWINPUTDEVICE", 16, 12, &[("usUsagePage", 0, 0), ("usUsage", 2, 2), ("dwFlags", 4, 4), ("hwndTarget", 8, 8)]),
    ("RAWINPUTDEVICELIST", 16, 8, &[("hDevice", 0, 0), ("dwType", 8, 4)]),
    ("RID_DEVICE_INFO", 32, 32, &[("cbSize", 0, 0), ("dwType", 4, 4), ("Anonymous", 8, 8)]),
    ("PROCESSENTRY32", 304, 296, &[("dwSize", 0, 0), ("cntUsage", 4, 4), ("th32ProcessID", 8, 8), ("th32DefaultHeapID", 16, 12), ("th32ModuleID", 24, 16), ("cntThreads", 28, 20), ("th32ParentProcessID", 32, 24), ("pcPriClassBase", 36, 28), ("dwFlags", 40, 32), ("szExeFile", 44, 36)]),
    ("PROCESSENTRY32W", 568, 556, &[("dwSize", 0, 0), ("cntUsage", 4, 4), ("th32ProcessID", 8, 8), ("th32DefaultHeapID", 16, 12), ("th32ModuleID", 24, 16), ("cntThreads", 28, 20), ("th32ParentProcessID", 32, 24), ("pcPriClassBase", 36, 28), ("dwFlags", 40, 32), ("szExeFile", 44, 36)]),
    ("OVERLAPPED", 32, 20, &[("Internal", 0, 0), ("InternalHigh", 8, 4), ("Anonymous", 16, 8), ("hEvent", 24, 16)]),
    ("OVERLAPPED_ENTRY", 32, 16, &[("lpCompletionKey", 0, 0), ("lpOverlapped", 8, 4), ("Internal", 16, 8), ("dwNumberOfBytesTransferred", 24, 12)]),
    ("SECURITY_ATTRIBUTES", 24, 12, &[("nLength", 0, 0), ("lpSecurityDescriptor", 8, 4), ("bInheritHandle", 16, 8)]),
    ("SECURITY_DESCRIPTOR", 40, 20, &[("Revision", 0, 0), ("Sbz1", 1, 1), ("Control", 2, 2), ("Owner", 8, 4), ("Group", 16, 8), ("Sacl", 24, 12), ("Dacl", 32, 16)]),
    ("TOKEN_USER", 16, 8, &[("User", 0, 0)]),
    ("TOKEN_GROUPS", 24, 12, &[("GroupCount", 0, 0), ("Groups", 8, 4)]),
    ("TOKEN_PRIVILEGES", 16, 16, &[("PrivilegeCount", 0, 0), ("Privileges", 4, 4)]),
    ("SID_AND_ATTRIBUTES", 16, 8, &[("Sid", 0, 0), ("Attributes", 8, 4)]),
    ("LUID_AND_ATTRIBUTES", 12, 12, &[("Luid", 0, 0), ("Attributes", 8, 8)]),
    ("ACL", 8, 8, &[("AclRevision", 0, 0), ("Sbz1", 1, 1), ("AclSize", 2, 2), ("AceCount", 4, 4), ("Sbz2", 6, 6)]),
    ("ACCESS_ALLOWED_ACE", 12, 12, &[("Header", 0, 0), ("Mask", 4, 4), ("SidStart", 8, 8)]),
    ("SID", 12, 12, &[("Revision", 0, 0), ("SubAuthorityCount", 1, 1), ("IdentifierAuthority", 2, 2), ("SubAuthority", 8, 8)]),
    ("WSADATA", 408, 400, &[("wVersion", 0, 0), ("wHighVersion", 2, 2), ("iMaxSockets", 4, 390), ("iMaxUdpDg", 6, 392), ("lpVendorInfo", 8, 396), ("szDescription", 16, 4), ("szSystemStatus", 273, 261)]),
    ("ADDRINFOA", 48, 32, &[("ai_flags", 0, 0), ("ai_family", 4, 4), ("ai_socktype", 8, 8), ("ai_protocol", 12, 12), ("ai_addrlen", 16, 16), ("ai_canonname", 24, 20), ("ai_addr", 32, 24), ("ai_next", 40, 28)]),
    ("ADDRINFOW", 48, 32, &[("ai_flags", 0, 0), ("ai_family", 4, 4), ("ai_socktype", 8, 8), ("ai_protocol", 12, 12), ("ai_addrlen", 16, 16), ("ai_canonname", 24, 20), ("ai_addr", 32, 24), ("ai_next", 40, 28)]),
    ("HOSTENT", 32, 16, &[("h_name", 0, 0), ("h_aliases", 8, 4), ("h_addrtype", 16, 8), ("h_length", 18, 10), ("h_addr_list", 24, 12)]),
    ("FD_SET", 520, 260, &[("fd_count", 0, 0), ("fd_array", 8, 4)]),
    ("WSABUF", 16, 8, &[("len", 0, 0), ("buf", 8, 4)]),
    ("WSAPOLLFD", 16, 8, &[("fd", 0, 0), ("events", 8, 4), ("revents", 10, 6)]),
    ("LINGER", 4, 4, &[("l_onoff", 0, 0), ("l_linger", 2, 2)]),
    ("WSANETWORKEVENTS", 44, 44, &[("lNetworkEvents", 0, 0), ("iErrorCode", 4, 4)]),
    ("SOCKADDR_IN", 16, 16, &[("sin_family", 0, 0), ("sin_port", 2, 2), ("sin_addr", 4, 4), ("sin_zero", 8, 8)]),
    ("SOCKADDR_IN6", 28, 28, &[("sin6_family", 0, 0), ("sin6_port", 2, 2), ("sin6_flowinfo", 4, 4), ("sin6_addr", 8, 8), ("Anonymous", 24, 24)]),
    ("TIME_ZONE_INFORMATION", 172, 172, &[("Bias", 0, 0), ("StandardName", 4, 4), ("StandardDate", 68, 68), ("StandardBias", 84, 84), ("DaylightName", 88, 88), ("DaylightDate", 152, 152), ("DaylightBias", 168, 168)]),
    ("DYNAMIC_TIME_ZONE_INFORMATION", 432, 432, &[("Bias", 0, 0), ("StandardName", 4, 4), ("StandardDate", 68, 68), ("StandardBias", 84, 84), ("DaylightName", 88, 88), ("DaylightDate", 152, 152), ("DaylightBias", 168, 168), ("TimeZoneKeyName", 172, 172), ("DynamicDaylightTimeDisabled", 428, 428)]),
    ("INPUT_RECORD", 20, 20, &[("EventType", 0, 0), ("Event", 4, 4)]),
    ("KEY_EVENT_RECORD", 16, 16, &[("bKeyDown", 0, 0), ("wRepeatCount", 4, 4), ("wVirtualKeyCode", 6, 6), ("wVirtualScanCode", 8, 8), ("uChar", 10, 10), ("dwControlKeyState", 12, 12)]),
    ("MOUSE_EVENT_RECORD", 16, 16, &[("dwMousePosition", 0, 0), ("dwButtonState", 4, 4), ("dwControlKeyState", 8, 8), ("dwEventFlags", 12, 12)]),
    ("CONSOLE_SCREEN_BUFFER_INFO", 22, 22, &[("dwSize", 0, 0), ("dwCursorPosition", 4, 4), ("wAttributes", 8, 8), ("srWindow", 10, 10), ("dwMaximumWindowSize", 18, 18)]),
    ("CONSOLE_CURSOR_INFO", 8, 8, &[("dwSize", 0, 0), ("bVisible", 4, 4)]),
    ("CHAR_INFO", 4, 4, &[("Char", 0, 0), ("Attributes", 2, 2)]),
    ("FILE_BASIC_INFO", 40, 40, &[("CreationTime", 0, 0), ("LastAccessTime", 8, 8), ("LastWriteTime", 16, 16), ("ChangeTime", 24, 24), ("FileAttributes", 32, 32)]),
    ("FILE_STANDARD_INFO", 24, 24, &[("AllocationSize", 0, 0), ("EndOfFile", 8, 8), ("NumberOfLinks", 16, 16), ("DeletePending", 20, 20), ("Directory", 21, 21)]),
    ("FILE_NAME_INFO", 8, 8, &[("FileNameLength", 0, 0), ("FileName", 4, 4)]),
    ("FILE_ATTRIBUTE_TAG_INFO", 8, 8, &[("FileAttributes", 0, 0), ("ReparseTag", 4, 4)]),
    ("FILE_ID_INFO", 24, 24, &[("VolumeSerialNumber", 0, 0), ("FileId", 8, 8)]),
    ("FILE_RENAME_INFO", 24, 16, &[("Anonymous", 0, 0), ("RootDirectory", 8, 4), ("FileNameLength", 16, 8), ("FileName", 20, 12)]),
    ("FILE_DISPOSITION_INFO", 1, 1, &[("DeleteFile", 0, 0)]),
    ("FILE_END_OF_FILE_INFO", 8, 8, &[("EndOfFile", 0, 0)]),
    ("FILE_NOTIFY_INFORMATION", 16, 16, &[("NextEntryOffset", 0, 0), ("Action", 4, 4), ("FileNameLength", 8, 8), ("FileName", 12, 12)]),
    ("WIN32_FIND_STREAM_DATA", 600, 600, &[("StreamSize", 0, 0), ("cStreamName", 8, 8)]),
    ("WIN32_FIND_DATAW", 592, 592, &[("dwFileAttributes", 0, 0), ("ftCreationTime", 4, 4), ("ftLastAccessTime", 12, 12), ("ftLastWriteTime", 20, 20), ("nFileSizeHigh", 28, 28), ("nFileSizeLow", 32, 32), ("dwReserved0", 36, 36), ("dwReserved1", 40, 40), ("cFileName", 44, 44), ("cAlternateFileName", 564, 564)]),
    ("WIN32_FIND_DATAA", 320, 320, &[("dwFileAttributes", 0, 0), ("ftCreationTime", 4, 4), ("ftLastAccessTime", 12, 12), ("ftLastWriteTime", 20, 20), ("nFileSizeHigh", 28, 28), ("nFileSizeLow", 32, 32), ("dwReserved0", 36, 36), ("dwReserved1", 40, 40), ("cFileName", 44, 44), ("cAlternateFileName", 304, 304)]),
    ("JOBOBJECT_BASIC_ACCOUNTING_INFORMATION", 48, 48, &[("TotalUserTime", 0, 0), ("TotalKernelTime", 8, 8), ("ThisPeriodTotalUserTime", 16, 16), ("ThisPeriodTotalKernelTime", 24, 24), ("TotalPageFaultCount", 32, 32), ("TotalProcesses", 36, 36), ("ActiveProcesses", 40, 40), ("TotalTerminatedProcesses", 44, 44)]),
    ("JOBOBJECT_BASIC_LIMIT_INFORMATION", 64, 48, &[("PerProcessUserTimeLimit", 0, 0), ("PerJobUserTimeLimit", 8, 8), ("LimitFlags", 16, 16), ("MinimumWorkingSetSize", 24, 20), ("MaximumWorkingSetSize", 32, 24), ("ActiveProcessLimit", 40, 28), ("Affinity", 48, 32), ("PriorityClass", 56, 36), ("SchedulingClass", 60, 40)]),
    ("PEB", 712, 472, &[("Reserved1", 0, 0), ("BeingDebugged", 2, 2), ("Reserved2", 3, 3), ("Reserved3", 8, 4), ("Ldr", 24, 12), ("ProcessParameters", 32, 16), ("Reserved4", 40, 20), ("AtlThunkSListPtr", 64, 32), ("Reserved5", 72, 36), ("Reserved6", 80, 40), ("Reserved7", 88, 44), ("Reserved8", 96, 48), ("AtlThunkSListPtr32", 100, 52), ("Reserved9", 104, 56), ("Reserved10", 464, 236), ("PostProcessInitRoutine", 560, 332), ("Reserved11", 568, 336), ("Reserved12", 696, 464), ("SessionId", 704, 468)]),
    ("RTL_USER_PROCESS_PARAMETERS", 128, 72, &[("Reserved1", 0, 0), ("Reserved2", 16, 16), ("ImagePathName", 96, 56), ("CommandLine", 112, 64)]),
    ("UNICODE_STRING", 16, 8, &[("Length", 0, 0), ("MaximumLength", 2, 2), ("Buffer", 8, 4)]),
    ("STARTUPINFOW", 104, 68, &[("cb", 0, 0), ("lpReserved", 8, 4), ("lpDesktop", 16, 8), ("lpTitle", 24, 12), ("dwX", 32, 16), ("dwY", 36, 20), ("dwXSize", 40, 24), ("dwYSize", 44, 28), ("dwXCountChars", 48, 32), ("dwYCountChars", 52, 36), ("dwFillAttribute", 56, 40), ("dwFlags", 60, 44), ("wShowWindow", 64, 48), ("cbReserved2", 66, 50), ("lpReserved2", 72, 52), ("hStdInput", 80, 56), ("hStdOutput", 88, 60), ("hStdError", 96, 64)]),
    ("PROCESS_INFORMATION", 24, 16, &[("hProcess", 0, 0), ("hThread", 8, 4), ("dwProcessId", 16, 8), ("dwThreadId", 20, 12)]),
];
