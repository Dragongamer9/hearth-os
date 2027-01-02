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
];
