//! What Windows' interfaces look like to a program: numbers, ids, the order of functions, and where things are in each struct. Written by tools/windows.py
//! from Microsoft's own `windows` crate 0.101.0 (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Don't change it by hand.
#![allow(dead_code, non_upper_case_globals)]

use crate::com::{guid, Guid, Hr};

pub const MM_MOM_OPEN: u32 = 967;
pub const MM_MOM_CLOSE: u32 = 968;
pub const MM_MOM_DONE: u32 = 969;
pub const MM_MOM_POSITIONCB: u32 = 970;
pub const MIDIERR_UNPREPARED: u32 = 64;
pub const MIDIERR_STILLPLAYING: u32 = 65;
pub const MIDIERR_NODEVICE: u32 = 68;
pub const MIDIERR_INVALIDSETUP: u32 = 69;
pub const MIDIERR_NOMAP: u32 = 66;
pub const MOD_SWSYNTH: u32 = 7;
pub const MIDICAPS_VOLUME: u32 = 1;
pub const MIDICAPS_LRVOLUME: u32 = 2;
pub const MIDICAPS_CACHE: u32 = 4;
pub const MIDICAPS_STREAM: u32 = 8;
pub const MHDR_DONE: u32 = 1;
pub const MHDR_PREPARED: u32 = 2;
pub const MHDR_INQUEUE: u32 = 4;
pub const MHDR_ISSTRM: u32 = 8;
pub const MIDIPROP_SET: u32 = 2147483648;
pub const MIDIPROP_GET: u32 = 1073741824;
pub const MIDIPROP_TIMEDIV: u32 = 1;
pub const MIDIPROP_TEMPO: u32 = 2;
pub const TIME_TICKS: u32 = 32;
pub const TIME_MIDI: u32 = 16;
pub const MEVT_F_CALLBACK: u32 = 1073741824;
pub const GUID_ConstantForce: Guid = guid("13541C20-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_RampForce: Guid = guid("13541C21-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Square: Guid = guid("13541C22-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Sine: Guid = guid("13541C23-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Triangle: Guid = guid("13541C24-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_SawtoothUp: Guid = guid("13541C25-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_SawtoothDown: Guid = guid("13541C26-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Spring: Guid = guid("13541C27-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Damper: Guid = guid("13541C28-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Inertia: Guid = guid("13541C29-8E33-11D0-9AD0-00A0C9A06E35");
pub const GUID_Friction: Guid = guid("13541C2A-8E33-11D0-9AD0-00A0C9A06E35");
pub const DIEFT_ALL: u32 = 0;
pub const DIEFT_CONSTANTFORCE: u32 = 1;
pub const DIEFT_RAMPFORCE: u32 = 2;
pub const DIEFT_PERIODIC: u32 = 3;
pub const DIEFT_CONDITION: u32 = 4;
pub const DIEFT_FFATTACK: u32 = 512;
pub const DIEFT_FFFADE: u32 = 1024;
pub const DIEP_DURATION: u32 = 1;
pub const DIEP_GAIN: u32 = 4;
pub const DIEP_AXES: u32 = 32;
pub const DIEP_DIRECTION: u32 = 64;
pub const DIEP_ENVELOPE: u32 = 128;
pub const DIEP_TYPESPECIFICPARAMS: u32 = 256;
pub const DIEP_STARTDELAY: u32 = 512;
pub const DIEP_TRIGGERBUTTON: u32 = 8;
pub const DIEP_TRIGGERREPEATINTERVAL: u32 = 16;
pub const DIEP_SAMPLEPERIOD: u32 = 2;
pub const DIEP_START: u32 = 536870912;
pub const DIEP_NORESTART: u32 = 1073741824;
pub const DIEP_NODOWNLOAD: u32 = 2147483648;
pub const DIEFF_OBJECTIDS: u32 = 1;
pub const DIEFF_OBJECTOFFSETS: u32 = 2;
pub const DIEFF_CARTESIAN: u32 = 16;
pub const DIEFF_POLAR: u32 = 32;
pub const DIEFF_SPHERICAL: u32 = 64;
pub const DIES_SOLO: u32 = 1;
pub const DIES_NODOWNLOAD: u32 = 2147483648;
pub const DIEGES_PLAYING: u32 = 1;
pub const DIEGES_EMULATED: u32 = 2;
pub const DISFFC_RESET: u32 = 1;
pub const DISFFC_STOPALL: u32 = 2;
pub const DISFFC_PAUSE: u32 = 4;
pub const DISFFC_CONTINUE: u32 = 8;
pub const DISFFC_SETACTUATORSON: u32 = 16;
pub const DISFFC_SETACTUATORSOFF: u32 = 32;
pub const DIGFFS_EMPTY: u32 = 1;
pub const DIGFFS_STOPPED: u32 = 2;
pub const DIGFFS_PAUSED: u32 = 4;
pub const DIGFFS_ACTUATORSON: u32 = 16;
pub const DIGFFS_ACTUATORSOFF: u32 = 32;
pub const DIGFFS_POWERON: u32 = 64;
pub const DIDC_FORCEFEEDBACK: u32 = 256;
pub const DIDC_FFATTACK: u32 = 512;
pub const DIDC_FFFADE: u32 = 1024;
pub const DIDC_STARTDELAY: u32 = 32768;
pub const DIDC_DEADBAND: u32 = 16384;
pub const DIDOI_FFACTUATOR: u32 = 1;
pub const DIDFT_FFACTUATOR: u32 = 16777216;
pub const DIERR_NOTDOWNLOADED: Hr = 0x80040203u32 as i32;
pub const DIERR_NOTEXCLUSIVEACQUIRED: Hr = 0x80040205u32 as i32;
pub const DIERR_INCOMPLETEEFFECT: Hr = 0x80040206u32 as i32;
pub const DIERR_EFFECTPLAYING: Hr = 0x80040208u32 as i32;
pub const DIERR_UNPLUGGED: Hr = 0x80040209u32 as i32;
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
pub const AF_INET: u32 = 2;
pub const API_QUERY_DATA_AVAILABLE: u32 = 2;
pub const API_READ_DATA: u32 = 3;
pub const API_RECEIVE_RESPONSE: u32 = 1;
pub const API_SEND_REQUEST: u32 = 5;
pub const API_WRITE_DATA: u32 = 4;
pub const AUTHTYPE_SERVER: u32 = 2;
pub const BINDSTATUS_BEGINDOWNLOADDATA: u32 = 4;
pub const BINDSTATUS_CONNECTING: u32 = 2;
pub const BINDSTATUS_DOWNLOADINGDATA: u32 = 5;
pub const BINDSTATUS_ENDDOWNLOADDATA: u32 = 6;
pub const CALG_AES_128: u32 = 26126;
pub const CALG_AES_256: u32 = 26128;
pub const CALG_ECDH_EPHEM: u32 = 44550;
pub const CALG_SHA1: u32 = 32772;
pub const CALG_SHA_256: u32 = 32780;
pub const CALG_SHA_384: u32 = 32781;
pub const CALG_SHA_512: u32 = 32782;
pub const CERT_CHAIN_POLICY_ALLOW_UNKNOWN_CA_FLAG: u32 = 16;
pub const CERT_CHAIN_POLICY_BASE: u32 = 1;
pub const CERT_CHAIN_POLICY_IGNORE_CA_REV_UNKNOWN_FLAG: u32 = 1024;
pub const CERT_CHAIN_POLICY_IGNORE_END_REV_UNKNOWN_FLAG: u32 = 256;
pub const CERT_CHAIN_POLICY_IGNORE_INVALID_NAME_FLAG: u32 = 64;
pub const CERT_CHAIN_POLICY_IGNORE_NOT_TIME_VALID_FLAG: u32 = 1;
pub const CERT_CHAIN_POLICY_IGNORE_WRONG_USAGE_FLAG: u32 = 32;
pub const CERT_CHAIN_POLICY_SSL: u32 = 4;
pub const CERT_CHAIN_REVOCATION_CHECK_CHAIN: u32 = 536870912;
pub const CERT_CHAIN_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT: u32 = 1073741824;
pub const CERT_CHAIN_REVOCATION_CHECK_END_CERT: u32 = 268435456;
pub const CERT_CLOSE_STORE_FORCE_FLAG: u32 = 1;
pub const CERT_E_CHAINING: Hr = 0x800b010au32 as i32;
pub const CERT_E_CN_NO_MATCH: Hr = 0x800b010fu32 as i32;
pub const CERT_E_CRITICAL: Hr = 0x800b0105u32 as i32;
pub const CERT_E_EXPIRED: Hr = 0x800b0101u32 as i32;
pub const CERT_E_INVALID_NAME: Hr = 0x800b0114u32 as i32;
pub const CERT_E_UNTRUSTEDROOT: Hr = 0x800b0109u32 as i32;
pub const CERT_E_WRONG_USAGE: Hr = 0x800b0110u32 as i32;
pub const CERT_FIND_ANY: u32 = 0;
pub const CERT_FIND_EXISTING: u32 = 851968;
pub const CERT_FIND_ISSUER_OF: u32 = 786432;
pub const CERT_FIND_ISSUER_STR_A: u32 = 458756;
pub const CERT_FIND_ISSUER_STR_W: u32 = 524292;
pub const CERT_FIND_SHA1_HASH: u32 = 65536;
pub const CERT_FIND_SUBJECT_NAME: u32 = 131079;
pub const CERT_FIND_SUBJECT_STR_A: u32 = 458759;
pub const CERT_FIND_SUBJECT_STR_W: u32 = 524295;
pub const CERT_NAME_ATTR_TYPE: u32 = 3;
pub const CERT_NAME_DNS_TYPE: u32 = 6;
pub const CERT_NAME_EMAIL_TYPE: u32 = 1;
pub const CERT_NAME_FRIENDLY_DISPLAY_TYPE: u32 = 5;
pub const CERT_NAME_ISSUER_FLAG: u32 = 1;
pub const CERT_NAME_RDN_TYPE: u32 = 2;
pub const CERT_NAME_SEARCH_ALL_NAMES_FLAG: u32 = 2;
pub const CERT_NAME_SIMPLE_DISPLAY_TYPE: u32 = 4;
pub const CERT_NAME_STR_CRLF_FLAG: u32 = 134217728;
pub const CERT_NAME_STR_REVERSE_FLAG: u32 = 33554432;
pub const CERT_NAME_STR_SEMICOLON_FLAG: u32 = 1073741824;
pub const CERT_SHA1_HASH_PROP_ID: u32 = 3;
pub const CERT_SHA256_HASH_PROP_ID: u32 = 107;
pub const CERT_STORE_ADD_ALWAYS: u32 = 4;
pub const CERT_STORE_ADD_NEW: u32 = 1;
pub const CERT_STORE_OPEN_EXISTING_FLAG: u32 = 16384;
pub const CERT_STORE_PROV_COLLECTION: u32 = 11;
pub const CERT_STORE_PROV_MEMORY: u32 = 2;
pub const CERT_STORE_PROV_SYSTEM_A: u32 = 9;
pub const CERT_STORE_PROV_SYSTEM_REGISTRY_A: u32 = 12;
pub const CERT_STORE_PROV_SYSTEM_REGISTRY_W: u32 = 13;
pub const CERT_STORE_PROV_SYSTEM_W: u32 = 10;
pub const CERT_TRUST_HAS_EXCLUDED_NAME_CONSTRAINT: u32 = 32768;
pub const CERT_TRUST_HAS_NAME_MATCH_ISSUER: u32 = 4;
pub const CERT_TRUST_HAS_WEAK_SIGNATURE: u32 = 1048576;
pub const CERT_TRUST_INVALID_BASIC_CONSTRAINTS: u32 = 1024;
pub const CERT_TRUST_INVALID_EXTENSION: u32 = 256;
pub const CERT_TRUST_IS_NOT_SIGNATURE_VALID: u32 = 8;
pub const CERT_TRUST_IS_NOT_TIME_VALID: u32 = 1;
pub const CERT_TRUST_IS_NOT_VALID_FOR_USAGE: u32 = 16;
pub const CERT_TRUST_IS_OFFLINE_REVOCATION: u32 = 16777216;
pub const CERT_TRUST_IS_PARTIAL_CHAIN: u32 = 65536;
pub const CERT_TRUST_IS_REVOKED: u32 = 4;
pub const CERT_TRUST_IS_SELF_SIGNED: u32 = 8;
pub const CERT_TRUST_IS_UNTRUSTED_ROOT: u32 = 32;
pub const CERT_TRUST_REVOCATION_STATUS_UNKNOWN: u32 = 64;
pub const CRYPT_E_ASN1_BADTAG: Hr = 0x8009310bu32 as i32;
pub const CRYPT_E_EXISTS: Hr = 0x80092005u32 as i32;
pub const CRYPT_E_NOT_FOUND: Hr = 0x80092004u32 as i32;
pub const CRYPT_E_REVOCATION_OFFLINE: Hr = 0x80092013u32 as i32;
pub const CRYPT_E_REVOKED: Hr = 0x80092010u32 as i32;
pub const CRYPT_STRING_ANY: u32 = 7;
pub const CRYPT_STRING_BASE64: u32 = 1;
pub const CRYPT_STRING_BASE64HEADER: u32 = 0;
pub const CRYPT_STRING_BASE64REQUESTHEADER: u32 = 3;
pub const CRYPT_STRING_BASE64X509CRLHEADER: u32 = 9;
pub const CRYPT_STRING_BASE64_ANY: u32 = 6;
pub const CRYPT_STRING_HEX: u32 = 4;
pub const CRYPT_STRING_HEXRAW: u32 = 12;
pub const CRYPT_STRING_NOCR: u32 = 2147483648;
pub const CRYPT_STRING_NOCRLF: u32 = 1073741824;
pub const ERROR_INTERNET_BAD_OPTION_LENGTH: u32 = 12010;
pub const ERROR_INTERNET_DISCONNECTED: u32 = 12163;
pub const ERROR_INVALID_DATA: u32 = 13;
pub const ERROR_INVALID_OPERATION: u32 = 4317;
pub const ERROR_WINHTTP_AUTODETECTION_FAILED: u32 = 12180;
pub const ERROR_WINHTTP_CANNOT_CONNECT: u32 = 12029;
pub const ERROR_WINHTTP_CONNECTION_ERROR: u32 = 12030;
pub const ERROR_WINHTTP_HEADER_ALREADY_EXISTS: u32 = 12155;
pub const ERROR_WINHTTP_HEADER_NOT_FOUND: u32 = 12150;
pub const ERROR_WINHTTP_HEADER_SIZE_OVERFLOW: u32 = 12182;
pub const ERROR_WINHTTP_INCORRECT_HANDLE_STATE: u32 = 12019;
pub const ERROR_WINHTTP_INCORRECT_HANDLE_TYPE: u32 = 12018;
pub const ERROR_WINHTTP_INTERNAL_ERROR: u32 = 12004;
pub const ERROR_WINHTTP_INVALID_OPTION: u32 = 12009;
pub const ERROR_WINHTTP_INVALID_QUERY_REQUEST: u32 = 12154;
pub const ERROR_WINHTTP_INVALID_SERVER_RESPONSE: u32 = 12152;
pub const ERROR_WINHTTP_INVALID_URL: u32 = 12005;
pub const ERROR_WINHTTP_NAME_NOT_RESOLVED: u32 = 12007;
pub const ERROR_WINHTTP_OPERATION_CANCELLED: u32 = 12017;
pub const ERROR_WINHTTP_REDIRECT_FAILED: u32 = 12156;
pub const ERROR_WINHTTP_SECURE_CERT_CN_INVALID: u32 = 12038;
pub const ERROR_WINHTTP_SECURE_CERT_DATE_INVALID: u32 = 12037;
pub const ERROR_WINHTTP_SECURE_CERT_REVOKED: u32 = 12170;
pub const ERROR_WINHTTP_SECURE_CERT_REV_FAILED: u32 = 12057;
pub const ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE: u32 = 12179;
pub const ERROR_WINHTTP_SECURE_CHANNEL_ERROR: u32 = 12157;
pub const ERROR_WINHTTP_SECURE_FAILURE: u32 = 12175;
pub const ERROR_WINHTTP_SECURE_INVALID_CA: u32 = 12045;
pub const ERROR_WINHTTP_SECURE_INVALID_CERT: u32 = 12169;
pub const ERROR_WINHTTP_TIMEOUT: u32 = 12002;
pub const ERROR_WINHTTP_UNRECOGNIZED_SCHEME: u32 = 12006;
pub const E_ABORT: Hr = 0x80004004u32 as i32;
pub const FILE_SKIP_SET_EVENT_ON_HANDLE: u32 = 2;
pub const ICU_ESCAPE: u32 = 2147483648;
pub const ICU_NO_ENCODE: u32 = 536870912;
pub const INET_E_AUTHENTICATION_REQUIRED: Hr = 0x800c0009u32 as i32;
pub const INET_E_CANNOT_CONNECT: Hr = 0x800c0004u32 as i32;
pub const INET_E_CONNECTION_TIMEOUT: Hr = 0x800c000bu32 as i32;
pub const INET_E_DOWNLOAD_FAILURE: Hr = 0x800c0008u32 as i32;
pub const INET_E_INVALID_CERTIFICATE: Hr = 0x800c0019u32 as i32;
pub const INET_E_INVALID_URL: Hr = 0x800c0002u32 as i32;
pub const INET_E_OBJECT_NOT_FOUND: Hr = 0x800c0006u32 as i32;
pub const INET_E_REDIRECT_FAILED: Hr = 0x800c0014u32 as i32;
pub const INET_E_RESOURCE_NOT_FOUND: Hr = 0x800c0005u32 as i32;
pub const INET_E_UNKNOWN_PROTOCOL: Hr = 0x800c000du32 as i32;
pub const INTERNET_CONNECTION_LAN: u32 = 2;
pub const INTERNET_CONNECTION_OFFLINE: u32 = 32;
pub const INTERNET_CONNECTION_PROXY: u32 = 4;
pub const INTERNET_FLAG_ASYNC: u32 = 268435456;
pub const INTERNET_FLAG_IGNORE_CERT_CN_INVALID: u32 = 4096;
pub const INTERNET_FLAG_IGNORE_CERT_DATE_INVALID: u32 = 8192;
pub const INTERNET_FLAG_IGNORE_REDIRECT_TO_HTTP: u32 = 32768;
pub const INTERNET_FLAG_NO_AUTO_REDIRECT: u32 = 2097152;
pub const INTERNET_FLAG_NO_COOKIES: u32 = 524288;
pub const INTERNET_FLAG_PRAGMA_NOCACHE: u32 = 256;
pub const INTERNET_FLAG_RELOAD: u32 = 2147483648;
pub const INTERNET_FLAG_SECURE: u32 = 8388608;
pub const INTERNET_HANDLE_TYPE_CONNECT_HTTP: u32 = 4;
pub const INTERNET_HANDLE_TYPE_HTTP_REQUEST: u32 = 13;
pub const INTERNET_HANDLE_TYPE_INTERNET: u32 = 1;
pub const INTERNET_OPEN_TYPE_DIRECT: u32 = 1;
pub const INTERNET_OPEN_TYPE_PRECONFIG: u32 = 0;
pub const INTERNET_OPEN_TYPE_PROXY: u32 = 3;
pub const INTERNET_OPTION_CONNECTED_STATE: u32 = 50;
pub const INTERNET_OPTION_CONNECT_RETRIES: u32 = 3;
pub const INTERNET_OPTION_CONNECT_TIMEOUT: u32 = 2;
pub const INTERNET_OPTION_CONTEXT_VALUE: u32 = 45;
pub const INTERNET_OPTION_CONTROL_RECEIVE_TIMEOUT: u32 = 6;
pub const INTERNET_OPTION_CONTROL_SEND_TIMEOUT: u32 = 5;
pub const INTERNET_OPTION_DATA_RECEIVE_TIMEOUT: u32 = 8;
pub const INTERNET_OPTION_DATA_SEND_TIMEOUT: u32 = 7;
pub const INTERNET_OPTION_ENABLE_HTTP_PROTOCOL: u32 = 148;
pub const INTERNET_OPTION_END_BROWSER_SESSION: u32 = 42;
pub const INTERNET_OPTION_ERROR_MASK: u32 = 62;
pub const INTERNET_OPTION_HANDLE_TYPE: u32 = 9;
pub const INTERNET_OPTION_HTTP_DECODING: u32 = 65;
pub const INTERNET_OPTION_IGNORE_OFFLINE: u32 = 77;
pub const INTERNET_OPTION_MAX_CONNS_PER_1_0_SERVER: u32 = 74;
pub const INTERNET_OPTION_MAX_CONNS_PER_SERVER: u32 = 73;
pub const INTERNET_OPTION_PARENT_HANDLE: u32 = 21;
pub const INTERNET_OPTION_PASSWORD: u32 = 29;
pub const INTERNET_OPTION_PER_CONNECTION_OPTION: u32 = 75;
pub const INTERNET_OPTION_PROXY: u32 = 38;
pub const INTERNET_OPTION_PROXY_PASSWORD: u32 = 44;
pub const INTERNET_OPTION_PROXY_SETTINGS_CHANGED: u32 = 95;
pub const INTERNET_OPTION_PROXY_USERNAME: u32 = 43;
pub const INTERNET_OPTION_READ_BUFFER_SIZE: u32 = 12;
pub const INTERNET_OPTION_REFRESH: u32 = 37;
pub const INTERNET_OPTION_REQUEST_FLAGS: u32 = 23;
pub const INTERNET_OPTION_RESET_URLCACHE_SESSION: u32 = 60;
pub const INTERNET_OPTION_SECURITY_FLAGS: u32 = 31;
pub const INTERNET_OPTION_SECURITY_KEY_BITNESS: u32 = 36;
pub const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
pub const INTERNET_OPTION_SUPPRESS_BEHAVIOR: u32 = 81;
pub const INTERNET_OPTION_URL: u32 = 34;
pub const INTERNET_OPTION_USERNAME: u32 = 28;
pub const INTERNET_OPTION_USER_AGENT: u32 = 41;
pub const INTERNET_OPTION_WRITE_BUFFER_SIZE: u32 = 13;
pub const INTERNET_PER_CONN_AUTOCONFIG_URL: u32 = 4;
pub const INTERNET_PER_CONN_FLAGS: u32 = 1;
pub const INTERNET_PER_CONN_FLAGS_UI: u32 = 10;
pub const INTERNET_PER_CONN_PROXY_BYPASS: u32 = 3;
pub const INTERNET_PER_CONN_PROXY_SERVER: u32 = 2;
pub const INTERNET_SCHEME_FTP: u32 = 1;
pub const INTERNET_SCHEME_HTTP: u32 = 3;
pub const INTERNET_SCHEME_HTTPS: u32 = 4;
pub const INTERNET_SERVICE_HTTP: u32 = 3;
pub const INTERNET_STATE_CONNECTED: u32 = 1;
pub const INTERNET_STATUS_HANDLE_CLOSING: u32 = 70;
pub const INTERNET_STATUS_HANDLE_CREATED: u32 = 60;
pub const INTERNET_STATUS_REDIRECT: u32 = 110;
pub const INTERNET_STATUS_REQUEST_COMPLETE: u32 = 100;
pub const INTERNET_STATUS_SENDING_REQUEST: u32 = 30;
pub const IPPROTO_IP: u32 = 0;
pub const IPPROTO_IPV6: u32 = 41;
pub const IPPROTO_TCP: u32 = 6;
pub const ISC_REQ_ALLOCATE_MEMORY: u32 = 256;
pub const ISC_REQ_DELEGATE: u32 = 1;
pub const ISC_REQ_MANUAL_CRED_VALIDATION: u32 = 524288;
pub const ISC_REQ_MUTUAL_AUTH: u32 = 2;
pub const ISC_REQ_USE_SUPPLIED_CREDS: u32 = 128;
pub const ISC_RET_ALLOCATED_MEMORY: u32 = 256;
pub const NTE_BAD_ALGID: Hr = 0x80090008u32 as i32;
pub const NameSamCompatible: u32 = 2;
pub const PROXY_TYPE_DIRECT: u32 = 1;
pub const PROXY_TYPE_PROXY: u32 = 2;
pub const SCHANNEL_CRED_VERSION: u32 = 4;
pub const SCHANNEL_SHUTDOWN: u32 = 1;
pub const SCH_CREDENTIALS_VERSION: u32 = 5;
pub const SCH_CRED_IGNORE_NO_REVOCATION_CHECK: u32 = 2048;
pub const SCH_CRED_IGNORE_REVOCATION_OFFLINE: u32 = 4096;
pub const SCH_CRED_MANUAL_CRED_VALIDATION: u32 = 8;
pub const SCH_CRED_NO_SERVERNAME_CHECK: u32 = 4;
pub const SCH_CRED_REVOCATION_CHECK_CHAIN: u32 = 512;
pub const SCH_CRED_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT: u32 = 1024;
pub const SCH_CRED_REVOCATION_CHECK_END_CERT: u32 = 256;
pub const SECBUFFER_ALERT: u32 = 17;
pub const SECBUFFER_APPLICATION_PROTOCOLS: u32 = 18;
pub const SECBUFFER_ATTRMASK: u32 = 4026531840;
pub const SECBUFFER_DATA: u32 = 1;
pub const SECBUFFER_EMPTY: u32 = 0;
pub const SECBUFFER_EXTRA: u32 = 5;
pub const SECBUFFER_MISSING: u32 = 4;
pub const SECBUFFER_STREAM_HEADER: u32 = 7;
pub const SECBUFFER_STREAM_TRAILER: u32 = 6;
pub const SECBUFFER_TOKEN: u32 = 2;
pub const SECPKG_ATTR_APPLICATION_PROTOCOL: u32 = 35;
pub const SECPKG_ATTR_CIPHER_INFO: u32 = 100;
pub const SECPKG_ATTR_CONNECTION_INFO: u32 = 90;
pub const SECPKG_ATTR_PACKAGE_INFO: u32 = 10;
pub const SECPKG_ATTR_REMOTE_CERT_CONTEXT: u32 = 83;
pub const SECPKG_ATTR_SIZES: u32 = 0;
pub const SECPKG_ATTR_STREAM_SIZES: u32 = 4;
pub const SECPKG_CRED_OUTBOUND: u32 = 2;
pub const SECPKG_FLAG_CLIENT_ONLY: u32 = 64;
pub const SECPKG_FLAG_CONNECTION: u32 = 16;
pub const SECPKG_FLAG_EXTENDED_ERROR: u32 = 128;
pub const SECPKG_FLAG_INTEGRITY: u32 = 1;
pub const SECPKG_FLAG_MULTI_REQUIRED: u32 = 32;
pub const SECPKG_FLAG_PRIVACY: u32 = 2;
pub const SECPKG_FLAG_STREAM: u32 = 1024;
pub const SECURITY_FLAG_IGNORE_CERT_CN_INVALID: u32 = 4096;
pub const SECURITY_FLAG_IGNORE_CERT_DATE_INVALID: u32 = 8192;
pub const SECURITY_FLAG_IGNORE_REVOCATION: u32 = 128;
pub const SECURITY_FLAG_IGNORE_UNKNOWN_CA: u32 = 256;
pub const SECURITY_FLAG_IGNORE_WRONG_USAGE: u32 = 512;
pub const SECURITY_FLAG_SECURE: u32 = 1;
pub const SECURITY_FLAG_STRENGTH_STRONG: u32 = 536870912;
pub const SECURITY_SUPPORT_PROVIDER_INTERFACE_VERSION: u32 = 1;
pub const SEC_E_ALGORITHM_MISMATCH: Hr = 0x80090331u32 as i32;
pub const SEC_E_APPLICATION_PROTOCOL_MISMATCH: Hr = 0x80090367u32 as i32;
pub const SEC_E_BUFFER_TOO_SMALL: Hr = 0x80090321u32 as i32;
pub const SEC_E_CERT_EXPIRED: Hr = 0x80090328u32 as i32;
pub const SEC_E_CERT_UNKNOWN: Hr = 0x80090327u32 as i32;
pub const SEC_E_CERT_WRONG_USAGE: Hr = 0x80090349u32 as i32;
pub const SEC_E_CONTEXT_EXPIRED: Hr = 0x80090317u32 as i32;
pub const SEC_E_DECRYPT_FAILURE: Hr = 0x80090330u32 as i32;
pub const SEC_E_ENCRYPT_FAILURE: Hr = 0x80090329u32 as i32;
pub const SEC_E_ILLEGAL_MESSAGE: Hr = 0x80090326u32 as i32;
pub const SEC_E_INCOMPLETE_MESSAGE: Hr = 0x80090318u32 as i32;
pub const SEC_E_INSUFFICIENT_MEMORY: Hr = 0x80090300u32 as i32;
pub const SEC_E_INTERNAL_ERROR: Hr = 0x80090304u32 as i32;
pub const SEC_E_INVALID_HANDLE: Hr = 0x80090301u32 as i32;
pub const SEC_E_INVALID_PARAMETER: Hr = 0x8009035du32 as i32;
pub const SEC_E_INVALID_TOKEN: Hr = 0x80090308u32 as i32;
pub const SEC_E_NO_CREDENTIALS: Hr = 0x8009030eu32 as i32;
pub const SEC_E_OK: Hr = 0x00000000u32 as i32;
pub const SEC_E_SECPKG_NOT_FOUND: Hr = 0x80090305u32 as i32;
pub const SEC_E_UNKNOWN_CREDENTIALS: Hr = 0x8009030du32 as i32;
pub const SEC_E_UNSUPPORTED_FUNCTION: Hr = 0x80090302u32 as i32;
pub const SEC_E_UNTRUSTED_ROOT: Hr = 0x80090325u32 as i32;
pub const SEC_E_WRONG_PRINCIPAL: Hr = 0x80090322u32 as i32;
pub const SEC_I_CONTEXT_EXPIRED: Hr = 0x00090317u32 as i32;
pub const SEC_I_CONTINUE_NEEDED: Hr = 0x00090312u32 as i32;
pub const SIO_BASE_HANDLE: u32 = 1207959586;
pub const SP_PROT_TLS1_2_CLIENT: u32 = 2048;
pub const SP_PROT_TLS1_3_CLIENT: u32 = 8192;
pub const STATUS_INVALID_HANDLE: u32 = 3221225480;
pub const STATUS_NOT_FOUND: u32 = 3221226021;
pub const STATUS_NO_MEMORY: u32 = 3221225495;
pub const STATUS_TIMEOUT: u32 = 258;
pub const SecApplicationProtocolNegotiationExt_ALPN: u32 = 2;
pub const SecApplicationProtocolNegotiationStatus_Success: u32 = 1;
pub const TRUST_E_BASIC_CONSTRAINTS: Hr = 0x80096019u32 as i32;
pub const TRUST_E_CERT_SIGNATURE: Hr = 0x80096004u32 as i32;
pub const UNISP_RPC_ID: u32 = 14;
pub const WINHTTP_ACCESS_TYPE_NAMED_PROXY: u32 = 3;
pub const WINHTTP_ACCESS_TYPE_NO_PROXY: u32 = 1;
pub const WINHTTP_ADDREQ_FLAG_ADD: u32 = 536870912;
pub const WINHTTP_ADDREQ_FLAG_ADD_IF_NEW: u32 = 268435456;
pub const WINHTTP_ADDREQ_FLAG_COALESCE_WITH_COMMA: u32 = 1073741824;
pub const WINHTTP_ADDREQ_FLAG_COALESCE_WITH_SEMICOLON: u32 = 16777216;
pub const WINHTTP_ADDREQ_FLAG_REPLACE: u32 = 2147483648;
pub const WINHTTP_AUTH_SCHEME_BASIC: u32 = 1;
pub const WINHTTP_AUTH_SCHEME_DIGEST: u32 = 8;
pub const WINHTTP_AUTH_SCHEME_NEGOTIATE: u32 = 16;
pub const WINHTTP_AUTH_SCHEME_NTLM: u32 = 2;
pub const WINHTTP_AUTH_TARGET_PROXY: u32 = 1;
pub const WINHTTP_AUTH_TARGET_SERVER: u32 = 0;
pub const WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE: u32 = 262144;
pub const WINHTTP_CALLBACK_STATUS_FLAG_CERT_CN_INVALID: u32 = 16;
pub const WINHTTP_CALLBACK_STATUS_FLAG_CERT_DATE_INVALID: u32 = 32;
pub const WINHTTP_CALLBACK_STATUS_FLAG_CERT_REVOKED: u32 = 4;
pub const WINHTTP_CALLBACK_STATUS_FLAG_CERT_REV_FAILED: u32 = 1;
pub const WINHTTP_CALLBACK_STATUS_FLAG_CERT_WRONG_USAGE: u32 = 64;
pub const WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CA: u32 = 8;
pub const WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CERT: u32 = 2;
pub const WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING: u32 = 2048;
pub const WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE: u32 = 131072;
pub const WINHTTP_CALLBACK_STATUS_READ_COMPLETE: u32 = 524288;
pub const WINHTTP_CALLBACK_STATUS_REDIRECT: u32 = 16384;
pub const WINHTTP_CALLBACK_STATUS_REQUEST_ERROR: u32 = 2097152;
pub const WINHTTP_CALLBACK_STATUS_SECURE_FAILURE: u32 = 65536;
pub const WINHTTP_CALLBACK_STATUS_SENDING_REQUEST: u32 = 16;
pub const WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE: u32 = 4194304;
pub const WINHTTP_CALLBACK_STATUS_WRITE_COMPLETE: u32 = 1048576;
pub const WINHTTP_DECOMPRESSION_FLAG_DEFLATE: u32 = 2;
pub const WINHTTP_DECOMPRESSION_FLAG_GZIP: u32 = 1;
pub const WINHTTP_DISABLE_COOKIES: u32 = 1;
pub const WINHTTP_DISABLE_KEEP_ALIVE: u32 = 8;
pub const WINHTTP_DISABLE_REDIRECTS: u32 = 2;
pub const WINHTTP_ENABLE_SSL_REVOCATION: u32 = 1;
pub const WINHTTP_FLAG_ASYNC: u32 = 268435456;
pub const WINHTTP_FLAG_REFRESH: u32 = 256;
pub const WINHTTP_FLAG_SECURE: u32 = 8388608;
pub const WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2: u32 = 2048;
pub const WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3: u32 = 8192;
pub const WINHTTP_HANDLE_TYPE_CONNECT: u32 = 2;
pub const WINHTTP_HANDLE_TYPE_REQUEST: u32 = 3;
pub const WINHTTP_HANDLE_TYPE_SESSION: u32 = 1;
pub const WINHTTP_INTERNET_SCHEME_FTP: u32 = 3;
pub const WINHTTP_INTERNET_SCHEME_HTTP: u32 = 1;
pub const WINHTTP_INTERNET_SCHEME_HTTPS: u32 = 2;
pub const WINHTTP_OPTION_ASSURED_NON_BLOCKING_CALLBACKS: u32 = 111;
pub const WINHTTP_OPTION_AUTOLOGON_POLICY: u32 = 77;
pub const WINHTTP_OPTION_CALLBACK: u32 = 1;
pub const WINHTTP_OPTION_CLIENT_CERT_CONTEXT: u32 = 47;
pub const WINHTTP_OPTION_CONNECT_RETRIES: u32 = 4;
pub const WINHTTP_OPTION_CONNECT_TIMEOUT: u32 = 3;
pub const WINHTTP_OPTION_CONTEXT_VALUE: u32 = 45;
pub const WINHTTP_OPTION_DECOMPRESSION: u32 = 118;
pub const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
pub const WINHTTP_OPTION_DISABLE_SECURE_PROTOCOL_FALLBACK: u32 = 144;
pub const WINHTTP_OPTION_DISABLE_STREAM_QUEUE: u32 = 139;
pub const WINHTTP_OPTION_ENABLE_FEATURE: u32 = 79;
pub const WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL: u32 = 133;
pub const WINHTTP_OPTION_HANDLE_TYPE: u32 = 9;
pub const WINHTTP_OPTION_HTTP2_KEEPALIVE: u32 = 164;
pub const WINHTTP_OPTION_HTTP_PROTOCOL_USED: u32 = 134;
pub const WINHTTP_OPTION_IGNORE_CERT_REVOCATION_OFFLINE: u32 = 155;
pub const WINHTTP_OPTION_IPV6_FAST_FALLBACK: u32 = 140;
pub const WINHTTP_OPTION_MAX_CONNS_PER_1_0_SERVER: u32 = 74;
pub const WINHTTP_OPTION_MAX_CONNS_PER_SERVER: u32 = 73;
pub const WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS: u32 = 89;
pub const WINHTTP_OPTION_MAX_RESPONSE_DRAIN_SIZE: u32 = 92;
pub const WINHTTP_OPTION_PARENT_HANDLE: u32 = 21;
pub const WINHTTP_OPTION_PASSWORD: u32 = 4097;
pub const WINHTTP_OPTION_PROXY: u32 = 38;
pub const WINHTTP_OPTION_PROXY_PASSWORD: u32 = 4099;
pub const WINHTTP_OPTION_PROXY_USERNAME: u32 = 4098;
pub const WINHTTP_OPTION_READ_BUFFER_SIZE: u32 = 12;
pub const WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT: u32 = 7;
pub const WINHTTP_OPTION_RECEIVE_TIMEOUT: u32 = 6;
pub const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
pub const WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS: u32 = 2;
pub const WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP: u32 = 1;
pub const WINHTTP_OPTION_REDIRECT_POLICY_NEVER: u32 = 0;
pub const WINHTTP_OPTION_REQUEST_PRIORITY: u32 = 58;
pub const WINHTTP_OPTION_RESOLVE_TIMEOUT: u32 = 2;
pub const WINHTTP_OPTION_SECURE_PROTOCOLS: u32 = 84;
pub const WINHTTP_OPTION_SECURITY_FLAGS: u32 = 31;
pub const WINHTTP_OPTION_SECURITY_KEY_BITNESS: u32 = 36;
pub const WINHTTP_OPTION_SEND_TIMEOUT: u32 = 5;
pub const WINHTTP_OPTION_SERVER_CERT_CONTEXT: u32 = 78;
pub const WINHTTP_OPTION_TCP_KEEPALIVE: u32 = 152;
pub const WINHTTP_OPTION_TLS_FALSE_START: u32 = 154;
pub const WINHTTP_OPTION_URL: u32 = 34;
pub const WINHTTP_OPTION_USERNAME: u32 = 4096;
pub const WINHTTP_OPTION_USER_AGENT: u32 = 41;
pub const WINHTTP_OPTION_WRITE_BUFFER_SIZE: u32 = 13;
pub const WINHTTP_QUERY_ACCEPT: u32 = 24;
pub const WINHTTP_QUERY_ACCEPT_ENCODING: u32 = 26;
pub const WINHTTP_QUERY_ACCEPT_LANGUAGE: u32 = 27;
pub const WINHTTP_QUERY_ACCEPT_RANGES: u32 = 42;
pub const WINHTTP_QUERY_AGE: u32 = 48;
pub const WINHTTP_QUERY_ALLOW: u32 = 7;
pub const WINHTTP_QUERY_AUTHORIZATION: u32 = 28;
pub const WINHTTP_QUERY_CACHE_CONTROL: u32 = 49;
pub const WINHTTP_QUERY_CONNECTION: u32 = 23;
pub const WINHTTP_QUERY_CONTENT_DESCRIPTION: u32 = 4;
pub const WINHTTP_QUERY_CONTENT_DISPOSITION: u32 = 47;
pub const WINHTTP_QUERY_CONTENT_ENCODING: u32 = 29;
pub const WINHTTP_QUERY_CONTENT_ID: u32 = 3;
pub const WINHTTP_QUERY_CONTENT_LANGUAGE: u32 = 6;
pub const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
pub const WINHTTP_QUERY_CONTENT_LOCATION: u32 = 51;
pub const WINHTTP_QUERY_CONTENT_MD5: u32 = 52;
pub const WINHTTP_QUERY_CONTENT_RANGE: u32 = 53;
pub const WINHTTP_QUERY_CONTENT_TRANSFER_ENCODING: u32 = 2;
pub const WINHTTP_QUERY_CONTENT_TYPE: u32 = 1;
pub const WINHTTP_QUERY_COOKIE: u32 = 44;
pub const WINHTTP_QUERY_CUSTOM: u32 = 65535;
pub const WINHTTP_QUERY_DATE: u32 = 9;
pub const WINHTTP_QUERY_ETAG: u32 = 54;
pub const WINHTTP_QUERY_EXPIRES: u32 = 10;
pub const WINHTTP_QUERY_FLAG_NUMBER: u32 = 536870912;
pub const WINHTTP_QUERY_FLAG_REQUEST_HEADERS: u32 = 2147483648;
pub const WINHTTP_QUERY_FLAG_SYSTEMTIME: u32 = 1073741824;
pub const WINHTTP_QUERY_HOST: u32 = 55;
pub const WINHTTP_QUERY_LAST_MODIFIED: u32 = 11;
pub const WINHTTP_QUERY_LOCATION: u32 = 33;
pub const WINHTTP_QUERY_MIME_VERSION: u32 = 0;
pub const WINHTTP_QUERY_PRAGMA: u32 = 17;
pub const WINHTTP_QUERY_PROXY_AUTHENTICATE: u32 = 41;
pub const WINHTTP_QUERY_RANGE: u32 = 62;
pub const WINHTTP_QUERY_RAW_HEADERS: u32 = 21;
pub const WINHTTP_QUERY_RAW_HEADERS_CRLF: u32 = 22;
pub const WINHTTP_QUERY_REFERER: u32 = 35;
pub const WINHTTP_QUERY_REQUEST_METHOD: u32 = 45;
pub const WINHTTP_QUERY_RETRY_AFTER: u32 = 36;
pub const WINHTTP_QUERY_SERVER: u32 = 37;
pub const WINHTTP_QUERY_SET_COOKIE: u32 = 43;
pub const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
pub const WINHTTP_QUERY_STATUS_TEXT: u32 = 20;
pub const WINHTTP_QUERY_TRANSFER_ENCODING: u32 = 63;
pub const WINHTTP_QUERY_UPGRADE: u32 = 64;
pub const WINHTTP_QUERY_USER_AGENT: u32 = 39;
pub const WINHTTP_QUERY_VARY: u32 = 65;
pub const WINHTTP_QUERY_VERSION: u32 = 18;
pub const WINHTTP_QUERY_VIA: u32 = 66;
pub const WINHTTP_QUERY_WARNING: u32 = 67;
pub const WINHTTP_QUERY_WWW_AUTHENTICATE: u32 = 40;
pub const X509_ASN_ENCODING: u32 = 1;
pub const ERROR_BAD_PIPE: u32 = 230;
pub const ERROR_FILE_CORRUPT: u32 = 1392;
pub const ERROR_GEN_FAILURE: u32 = 31;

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
    ("IDirectInputEffect", guid("E7E1F7C0-88D2-11D0-9AD0-00A0C9A06E35"), &[("Initialize", "p4p", "4"), ("GetEffectGuid", "p", "4"), ("GetParameters", "p4", "4"), ("SetParameters", "p4", "4"), ("Start", "44", "4"), ("Stop", "", "4"), ("GetEffectStatus", "p", "4"), ("Download", "", "4"), ("Unload", "", "4"), ("Escape", "p", "4")]),
    ("IFileDialog", guid("42F85136-DB7E-439C-85F1-E4075D135FC8"), &[("Show", "p", "4"), ("SetFileTypes", "4p", "4"), ("SetFileTypeIndex", "4", "4"), ("GetFileTypeIndex", "p", "4"), ("Advise", "pp", "4"), ("Unadvise", "4", "4"), ("SetOptions", "4", "4"), ("GetOptions", "p", "4"), ("SetDefaultFolder", "p", "4"), ("SetFolder", "p", "4"), ("GetFolder", "p", "4"), ("GetCurrentSelection", "p", "4"), ("SetFileName", "p", "4"), ("GetFileName", "p", "4"), ("SetTitle", "p", "4"), ("SetOkButtonLabel", "p", "4"), ("SetFileNameLabel", "p", "4"), ("GetResult", "p", "4"), ("AddPlace", "p4", "4"), ("SetDefaultExtension", "p", "4"), ("Close", "4", "4"), ("SetClientGuid", "p", "4"), ("ClearClientData", "", "4"), ("SetFilter", "p", "4")]),
    ("IFileOpenDialog", guid("D57C7288-D4AD-4768-BE02-9D969532D960"), &[("Show", "p", "4"), ("SetFileTypes", "4p", "4"), ("SetFileTypeIndex", "4", "4"), ("GetFileTypeIndex", "p", "4"), ("Advise", "pp", "4"), ("Unadvise", "4", "4"), ("SetOptions", "4", "4"), ("GetOptions", "p", "4"), ("SetDefaultFolder", "p", "4"), ("SetFolder", "p", "4"), ("GetFolder", "p", "4"), ("GetCurrentSelection", "p", "4"), ("SetFileName", "p", "4"), ("GetFileName", "p", "4"), ("SetTitle", "p", "4"), ("SetOkButtonLabel", "p", "4"), ("SetFileNameLabel", "p", "4"), ("GetResult", "p", "4"), ("AddPlace", "p4", "4"), ("SetDefaultExtension", "p", "4"), ("Close", "4", "4"), ("SetClientGuid", "p", "4"), ("ClearClientData", "", "4"), ("SetFilter", "p", "4"), ("GetResults", "p", "4"), ("GetSelectedItems", "p", "4")]),
    ("IFileSaveDialog", guid("84BCCD23-5FDE-4CDB-AEA4-AF64B83D78AB"), &[("Show", "p", "4"), ("SetFileTypes", "4p", "4"), ("SetFileTypeIndex", "4", "4"), ("GetFileTypeIndex", "p", "4"), ("Advise", "pp", "4"), ("Unadvise", "4", "4"), ("SetOptions", "4", "4"), ("GetOptions", "p", "4"), ("SetDefaultFolder", "p", "4"), ("SetFolder", "p", "4"), ("GetFolder", "p", "4"), ("GetCurrentSelection", "p", "4"), ("SetFileName", "p", "4"), ("GetFileName", "p", "4"), ("SetTitle", "p", "4"), ("SetOkButtonLabel", "p", "4"), ("SetFileNameLabel", "p", "4"), ("GetResult", "p", "4"), ("AddPlace", "p4", "4"), ("SetDefaultExtension", "p", "4"), ("Close", "4", "4"), ("SetClientGuid", "p", "4"), ("ClearClientData", "", "4"), ("SetFilter", "p", "4"), ("SetSaveAsItem", "p", "4"), ("SetProperties", "p", "4"), ("SetCollectedProperties", "p4", "4"), ("GetProperties", "p", "4"), ("ApplyProperties", "pppp", "4")]),
    ("IShellItem", guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), &[("BindToHandler", "pppp", "4"), ("GetParent", "p", "4"), ("GetDisplayName", "4p", "4"), ("GetAttributes", "4p", "4"), ("Compare", "p4p", "4")]),
    ("IShellItemArray", guid("B63EA76D-1F85-456F-A19C-48159EFA858B"), &[("BindToHandler", "pppp", "4"), ("GetPropertyStore", "4pp", "4"), ("GetPropertyDescriptionList", "ppp", "4"), ("GetAttributes", "44p", "4"), ("GetCount", "p", "4"), ("GetItemAt", "4p", "4"), ("EnumItems", "p", "4")]),
    ("IFileDialogEvents", guid("973510DB-7D7F-452B-8975-74A85828D354"), &[("OnFileOk", "p", "4"), ("OnFolderChanging", "pp", "4"), ("OnFolderChange", "p", "4"), ("OnSelectionChange", "p", "4"), ("OnShareViolation", "ppp", "4"), ("OnTypeChange", "p", "4"), ("OnOverwrite", "ppp", "4")]),
    ("IFileDialogCustomize", guid("E6FDD21A-163F-4975-9C8C-A69F1BA37034"), &[("EnableOpenDropDown", "4", "4"), ("AddMenu", "4p", "4"), ("AddPushButton", "4p", "4"), ("AddComboBox", "4", "4"), ("AddRadioButtonList", "4", "4"), ("AddCheckButton", "4p4", "4"), ("AddEditBox", "4p", "4"), ("AddSeparator", "4", "4"), ("AddText", "4p", "4"), ("SetControlLabel", "4p", "4"), ("GetControlState", "4p", "4"), ("SetControlState", "44", "4"), ("GetEditBoxText", "4p", "4"), ("SetEditBoxText", "4p", "4"), ("GetCheckButtonState", "4p", "4"), ("SetCheckButtonState", "44", "4"), ("AddControlItem", "44p", "4"), ("RemoveControlItem", "44", "4"), ("RemoveAllControlItems", "4", "4"), ("GetControlItemState", "44p", "4"), ("SetControlItemState", "444", "4"), ("GetSelectedControlItem", "4p", "4"), ("SetSelectedControlItem", "44", "4"), ("StartVisualGroup", "4p", "4"), ("EndVisualGroup", "", "4"), ("MakeProminent", "4", "4"), ("SetControlItemText", "44p", "4")]),
    ("IModalWindow", guid("B4DB1657-70D7-485E-8E3E-6FCB5A5C1802"), &[("Show", "p", "4")]),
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
pub const IID_IDirectInputEffect: Guid = guid("E7E1F7C0-88D2-11D0-9AD0-00A0C9A06E35");
pub const IID_IFileDialog: Guid = guid("42F85136-DB7E-439C-85F1-E4075D135FC8");
pub const IID_IFileOpenDialog: Guid = guid("D57C7288-D4AD-4768-BE02-9D969532D960");
pub const IID_IFileSaveDialog: Guid = guid("84BCCD23-5FDE-4CDB-AEA4-AF64B83D78AB");
pub const IID_IShellItem: Guid = guid("43826D1E-E718-42EE-BC55-A1E261C37BFE");
pub const IID_IShellItemArray: Guid = guid("B63EA76D-1F85-456F-A19C-48159EFA858B");
pub const IID_IFileDialogEvents: Guid = guid("973510DB-7D7F-452B-8975-74A85828D354");
pub const IID_IFileDialogCustomize: Guid = guid("E6FDD21A-163F-4975-9C8C-A69F1BA37034");
pub const IID_IModalWindow: Guid = guid("B4DB1657-70D7-485E-8E3E-6FCB5A5C1802");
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
    pub const IBindStatusCallback_OnStartBinding: usize = 3;
    pub const IBindStatusCallback_GetPriority: usize = 4;
    pub const IBindStatusCallback_OnLowResource: usize = 5;
    pub const IBindStatusCallback_OnProgress: usize = 6;
    pub const IBindStatusCallback_OnStopBinding: usize = 7;
    pub const IBindStatusCallback_GetBindInfo: usize = 8;
    pub const IBindStatusCallback_OnDataAvailable: usize = 9;
    pub const IBindStatusCallback_OnObjectAvailable: usize = 10;
}

/// Each struct: how long it is in a 64 and in a 32 bit program, and where each of its parts is.
pub type Parts = &'static [(&'static str, usize, usize)];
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
    ("NMHDR", 24, 12, &[("hwndFrom", 0, 0), ("idFrom", 8, 4), ("code", 16, 8)]),
    ("LVITEMW", 88, 60, &[("mask", 0, 0), ("iItem", 4, 4), ("iSubItem", 8, 8), ("state", 12, 12), ("stateMask", 16, 16), ("pszText", 24, 20), ("cchTextMax", 32, 24), ("iImage", 36, 28), ("lParam", 40, 32), ("iIndent", 48, 36), ("iGroupId", 52, 40), ("cColumns", 56, 44), ("puColumns", 64, 48), ("piColFmt", 72, 52), ("iGroup", 80, 56)]),
    ("LVCOLUMNW", 56, 44, &[("mask", 0, 0), ("fmt", 4, 4), ("cx", 8, 8), ("pszText", 16, 12), ("cchTextMax", 24, 16), ("iSubItem", 28, 20), ("iImage", 32, 24), ("iOrder", 36, 28), ("cxMin", 40, 32), ("cxDefault", 44, 36), ("cxIdeal", 48, 40)]),
    ("LVFINDINFOW", 40, 24, &[("flags", 0, 0), ("psz", 8, 4), ("lParam", 16, 8), ("pt", 24, 12), ("vkDirection", 32, 20)]),
    ("LVHITTESTINFO", 24, 24, &[("pt", 0, 0), ("flags", 8, 8), ("iItem", 12, 12), ("iSubItem", 16, 16), ("iGroup", 20, 20)]),
    ("NMLISTVIEW", 64, 44, &[("hdr", 0, 0), ("iItem", 24, 12), ("iSubItem", 28, 16), ("uNewState", 32, 20), ("uOldState", 36, 24), ("uChanged", 40, 28), ("ptAction", 44, 32), ("lParam", 56, 40)]),
    ("NMITEMACTIVATE", 72, 48, &[("hdr", 0, 0), ("iItem", 24, 12), ("iSubItem", 28, 16), ("uNewState", 32, 20), ("uOldState", 36, 24), ("uChanged", 40, 28), ("ptAction", 44, 32), ("lParam", 56, 40), ("uKeyFlags", 64, 44)]),
    ("NMCUSTOMDRAW", 80, 48, &[("hdr", 0, 0), ("dwDrawStage", 24, 12), ("hdc", 32, 16), ("rc", 40, 20), ("dwItemSpec", 56, 36), ("uItemState", 64, 40), ("lItemlParam", 72, 44)]),
    ("NMLVCUSTOMDRAW", 136, 104, &[("nmcd", 0, 0), ("clrText", 80, 48), ("clrTextBk", 84, 52), ("iSubItem", 88, 56), ("dwItemType", 92, 60), ("clrFace", 96, 64), ("iIconEffect", 100, 68), ("iIconPhase", 104, 72), ("iPartId", 108, 76), ("iStateId", 112, 80), ("rcText", 116, 84), ("uAlign", 132, 100)]),
    ("NMLVDISPINFOW", 112, 72, &[("hdr", 0, 0), ("item", 24, 12)]),
    ("NMLVCACHEHINT", 32, 20, &[("hdr", 0, 0), ("iFrom", 24, 12), ("iTo", 28, 16)]),
    ("NMLVFINDITEMW", 72, 40, &[("hdr", 0, 0), ("iStart", 24, 12), ("lvfi", 32, 16)]),
    ("NMLVODSTATECHANGE", 40, 28, &[("hdr", 0, 0), ("iFrom", 24, 12), ("iTo", 28, 16), ("uNewState", 32, 20), ("uOldState", 36, 24)]),
    ("HDITEMW", 72, 48, &[("mask", 0, 0), ("cxy", 4, 4), ("pszText", 8, 8), ("hbm", 16, 12), ("cchTextMax", 24, 16), ("fmt", 28, 20), ("lParam", 32, 24), ("iImage", 40, 28), ("iOrder", 44, 32), ("type", 48, 36), ("pvFilter", 56, 40), ("state", 64, 44)]),
    ("HDLAYOUT", 16, 8, &[("prc", 0, 0), ("pwpos", 8, 4)]),
    ("HDHITTESTINFO", 16, 16, &[("pt", 0, 0), ("flags", 8, 8), ("iItem", 12, 12)]),
    ("NMHEADERW", 40, 24, &[("hdr", 0, 0), ("iItem", 24, 12), ("iButton", 28, 16), ("pitem", 32, 20)]),
    ("TCITEMW", 40, 28, &[("mask", 0, 0), ("dwState", 4, 4), ("dwStateMask", 8, 8), ("pszText", 16, 12), ("cchTextMax", 24, 16), ("iImage", 28, 20), ("lParam", 32, 24)]),
    ("TCHITTESTINFO", 12, 12, &[("pt", 0, 0), ("flags", 8, 8)]),
    ("TBBUTTON", 32, 20, &[("iBitmap", 0, 0), ("idCommand", 4, 4), ("fsState", 8, 8), ("fsStyle", 9, 9), ("bReserved", 10, 10), ("dwData", 16, 12), ("iString", 24, 16)]),
    ("TBBUTTONINFOW", 48, 32, &[("cbSize", 0, 0), ("dwMask", 4, 4), ("idCommand", 8, 8), ("iImage", 12, 12), ("fsState", 16, 16), ("fsStyle", 17, 17), ("cx", 18, 18), ("lParam", 24, 20), ("pszText", 32, 24), ("cchText", 40, 28)]),
    ("TBADDBITMAP", 16, 8, &[("hInst", 0, 0), ("nID", 8, 4)]),
    ("NMTOOLBARW", 96, 60, &[("hdr", 0, 0), ("iItem", 24, 12), ("tbButton", 32, 16), ("cchText", 64, 36), ("pszText", 72, 40), ("rcButton", 80, 44)]),
    ("NMTBGETINFOTIPW", 48, 28, &[("hdr", 0, 0), ("pszText", 24, 12), ("cchTextMax", 32, 16), ("iItem", 36, 20), ("lParam", 40, 24)]),
    ("NMTBDISPINFOW", 64, 36, &[("hdr", 0, 0), ("dwMask", 24, 12), ("idCommand", 28, 16), ("lParam", 32, 20), ("iImage", 40, 24), ("pszText", 48, 28), ("cchText", 56, 32)]),
    ("NMTBHOTITEM", 40, 24, &[("hdr", 0, 0), ("idOld", 24, 12), ("idNew", 28, 16), ("dwFlags", 32, 20)]),
    ("NMTBCUSTOMDRAW", 160, 112, &[("nmcd", 0, 0), ("hbrMonoDither", 80, 48), ("hbrLines", 88, 52), ("hpenLines", 96, 56), ("clrText", 104, 60), ("clrMark", 108, 64), ("clrTextHighlight", 112, 68), ("clrBtnFace", 116, 72), ("clrBtnHighlight", 120, 76), ("clrHighlightHotTrack", 124, 80), ("rcText", 128, 84), ("nStringBkMode", 144, 100), ("nHLStringBkMode", 148, 104), ("iListGap", 152, 108)]),
    ("TBMETRICS", 32, 32, &[("cbSize", 0, 0), ("dwMask", 4, 4), ("cxPad", 8, 8), ("cyPad", 12, 12), ("cxBarPad", 16, 16), ("cyBarPad", 20, 20), ("cxButtonSpacing", 24, 24), ("cyButtonSpacing", 28, 28)]),
    ("NMTTDISPINFOW", 216, 188, &[("hdr", 0, 0), ("lpszText", 24, 12), ("szText", 32, 16), ("hinst", 192, 176), ("uFlags", 200, 180), ("lParam", 208, 184)]),
    ("NMMOUSE", 56, 32, &[("hdr", 0, 0), ("dwItemSpec", 24, 12), ("dwItemData", 32, 16), ("pt", 40, 20), ("dwHitInfo", 48, 28)]),
    ("REBARINFO", 16, 12, &[("cbSize", 0, 0), ("fMask", 4, 4), ("himl", 8, 8)]),
    ("REBARBANDINFOW", 128, 100, &[("cbSize", 0, 0), ("fMask", 4, 4), ("fStyle", 8, 8), ("clrFore", 12, 12), ("clrBack", 16, 16), ("lpText", 24, 20), ("cch", 32, 24), ("iImage", 36, 28), ("hwndChild", 40, 32), ("cxMinChild", 48, 36), ("cyMinChild", 52, 40), ("cx", 56, 44), ("hbmBack", 64, 48), ("wID", 72, 52), ("cyChild", 76, 56), ("cyMaxChild", 80, 60), ("cyIntegral", 84, 64), ("cxIdeal", 88, 68), ("lParam", 96, 72), ("cxHeader", 104, 76), ("rcChevronLocation", 108, 80), ("uChevronState", 124, 96)]),
    ("RBHITTESTINFO", 16, 16, &[("pt", 0, 0), ("flags", 8, 8), ("iBand", 12, 12)]),
    ("NMREBARCHILDSIZE", 64, 52, &[("hdr", 0, 0), ("uBand", 24, 12), ("wID", 28, 16), ("rcChild", 32, 20), ("rcBand", 48, 36)]),
    ("NMREBARCHEVRON", 64, 44, &[("hdr", 0, 0), ("uBand", 24, 12), ("wID", 28, 16), ("lParam", 32, 20), ("rc", 40, 24), ("lParamNM", 56, 40)]),
    ("NMREBAR", 48, 32, &[("hdr", 0, 0), ("dwMask", 24, 12), ("uBand", 28, 16), ("fStyle", 32, 20), ("wID", 36, 24), ("lParam", 40, 28)]),
    ("NMUPDOWN", 32, 20, &[("hdr", 0, 0), ("iPos", 24, 12), ("iDelta", 28, 16)]),
    ("UDACCEL", 8, 8, &[("nSec", 0, 0), ("nInc", 4, 4)]),
    ("NMTRBTHUMBPOSCHANGING", 32, 20, &[("hdr", 0, 0), ("dwPos", 24, 12), ("nReason", 28, 16)]),
    ("NMSELCHANGE", 56, 44, &[("nmhdr", 0, 0), ("stSelStart", 24, 12), ("stSelEnd", 40, 28)]),
    ("NMDAYSTATE", 56, 36, &[("nmhdr", 0, 0), ("stStart", 24, 12), ("cDayState", 40, 28), ("prgDayState", 48, 32)]),
    ("NMVIEWCHANGE", 32, 20, &[("nmhdr", 0, 0), ("dwOldView", 24, 12), ("dwNewView", 28, 16)]),
    ("MCHITTESTINFO", 60, 60, &[("cbSize", 0, 0), ("pt", 4, 4), ("uHit", 12, 12), ("st", 16, 16), ("rc", 32, 32), ("iOffset", 48, 48), ("iRow", 52, 52), ("iCol", 56, 56)]),
    ("MCGRIDINFO", 96, 84, &[("cbSize", 0, 0), ("dwPart", 4, 4), ("dwFlags", 8, 8), ("iCalendar", 12, 12), ("iRow", 16, 16), ("iCol", 20, 20), ("bSelected", 24, 24), ("stStart", 28, 28), ("stEnd", 44, 44), ("rc", 60, 60), ("pszName", 80, 76), ("cchName", 88, 80)]),
    ("NMDATETIMECHANGE", 48, 32, &[("nmhdr", 0, 0), ("dwFlags", 24, 12), ("st", 28, 16)]),
    ("NMDATETIMEFORMATW", 184, 164, &[("nmhdr", 0, 0), ("pszFormat", 24, 12), ("st", 32, 16), ("pszDisplay", 48, 32), ("szDisplay", 56, 36)]),
    ("NMDATETIMEFORMATQUERYW", 40, 24, &[("nmhdr", 0, 0), ("pszFormat", 24, 12), ("szMax", 32, 16)]),
    ("NMDATETIMESTRINGW", 56, 36, &[("nmhdr", 0, 0), ("pszUserString", 24, 12), ("st", 32, 16), ("dwFlags", 48, 32)]),
    ("NMDATETIMEWMKEYDOWNW", 56, 36, &[("nmhdr", 0, 0), ("nVirtKey", 24, 12), ("pszFormat", 32, 16), ("st", 40, 20)]),
    ("DATETIMEPICKERINFO", 72, 56, &[("cbSize", 0, 0), ("rcCheck", 4, 4), ("stateCheck", 20, 20), ("rcButton", 24, 24), ("stateButton", 40, 40), ("hwndEdit", 48, 44), ("hwndUD", 56, 48), ("hwndDropDown", 64, 52)]),
    ("NMIPADDRESS", 32, 20, &[("hdr", 0, 0), ("iField", 24, 12), ("iValue", 28, 16)]),
    ("NMLINK", 4304, 4292, &[("hdr", 0, 0), ("item", 24, 12)]),
    ("LITEM", 4280, 4280, &[("mask", 0, 0), ("iLink", 4, 4), ("state", 8, 8), ("stateMask", 12, 12), ("szID", 16, 16), ("szUrl", 112, 112)]),
    ("CHOOSECOLORW", 72, 36, &[("lStructSize", 0, 0), ("hwndOwner", 8, 4), ("hInstance", 16, 8), ("rgbResult", 24, 12), ("lpCustColors", 32, 16), ("Flags", 40, 20), ("lCustData", 48, 24), ("lpfnHook", 56, 28), ("lpTemplateName", 64, 32)]),
    ("CHOOSEFONTW", 104, 60, &[("lStructSize", 0, 0), ("hwndOwner", 8, 4), ("hDC", 16, 8), ("lpLogFont", 24, 12), ("iPointSize", 32, 16), ("Flags", 36, 20), ("rgbColors", 40, 24), ("lCustData", 48, 28), ("lpfnHook", 56, 32), ("lpTemplateName", 64, 36), ("hInstance", 72, 40), ("lpszStyle", 80, 44), ("nFontType", 88, 48), ("___MISSING_ALIGNMENT__", 90, 50), ("nSizeMin", 92, 52), ("nSizeMax", 96, 56)]),
    ("PRINTDLGW", 120, 66, &[("lStructSize", 0, 0), ("hwndOwner", 8, 4), ("hDevMode", 16, 8), ("hDevNames", 24, 12), ("hDC", 32, 16), ("Flags", 40, 20), ("nFromPage", 44, 24), ("nToPage", 46, 26), ("nMinPage", 48, 28), ("nMaxPage", 50, 30), ("nCopies", 52, 32), ("hInstance", 56, 34), ("lCustData", 64, 38), ("lpfnPrintHook", 72, 42), ("lpfnSetupHook", 80, 46), ("lpPrintTemplateName", 88, 50), ("lpSetupTemplateName", 96, 54), ("hPrintTemplate", 104, 58), ("hSetupTemplate", 112, 62)]),
    ("PRINTDLGEXW", 136, 84, &[("lStructSize", 0, 0), ("hwndOwner", 8, 4), ("hDevMode", 16, 8), ("hDevNames", 24, 12), ("hDC", 32, 16), ("Flags", 40, 20), ("Flags2", 44, 24), ("ExclusionFlags", 48, 28), ("nPageRanges", 52, 32), ("nMaxPageRanges", 56, 36), ("lpPageRanges", 64, 40), ("nMinPage", 72, 44), ("nMaxPage", 76, 48), ("nCopies", 80, 52), ("hInstance", 88, 56), ("lpPrintTemplateName", 96, 60), ("lpCallback", 104, 64), ("nPropertyPages", 112, 68), ("lphPropertyPages", 120, 72), ("nStartPage", 128, 76), ("dwResultAction", 132, 80)]),
    ("PAGESETUPDLGW", 128, 84, &[("lStructSize", 0, 0), ("hwndOwner", 8, 4), ("hDevMode", 16, 8), ("hDevNames", 24, 12), ("Flags", 32, 16), ("ptPaperSize", 36, 20), ("rtMinMargin", 44, 28), ("rtMargin", 60, 44), ("hInstance", 80, 60), ("lCustData", 88, 64), ("lpfnPageSetupHook", 96, 68), ("lpfnPagePaintHook", 104, 72), ("lpPageSetupTemplateName", 112, 76), ("hPageSetupTemplate", 120, 80)]),
    ("DEVNAMES", 8, 8, &[("wDriverOffset", 0, 0), ("wDeviceOffset", 2, 2), ("wOutputOffset", 4, 4), ("wDefault", 6, 6)]),
    ("DEVMODEW", 220, 220, &[("dmDeviceName", 0, 0), ("dmSpecVersion", 64, 64), ("dmDriverVersion", 66, 66), ("dmSize", 68, 68), ("dmDriverExtra", 70, 70), ("dmFields", 72, 72), ("Anonymous1", 76, 76), ("dmColor", 92, 92), ("dmDuplex", 94, 94), ("dmYResolution", 96, 96), ("dmTTOption", 98, 98), ("dmCollate", 100, 100), ("dmFormName", 102, 102), ("dmLogPixels", 166, 166), ("dmBitsPerPel", 168, 168), ("dmPelsWidth", 172, 172), ("dmPelsHeight", 176, 176), ("Anonymous2", 180, 180), ("dmDisplayFrequency", 184, 184), ("dmICMMethod", 188, 188), ("dmICMIntent", 192, 192), ("dmMediaType", 196, 196), ("dmDitherType", 200, 200), ("dmReserved1", 204, 204), ("dmReserved2", 208, 208), ("dmPanningWidth", 212, 212), ("dmPanningHeight", 216, 216)]),
    ("DEVMODEA", 156, 156, &[("dmDeviceName", 0, 0), ("dmSpecVersion", 32, 32), ("dmDriverVersion", 34, 34), ("dmSize", 36, 36), ("dmDriverExtra", 38, 38), ("dmFields", 40, 40), ("Anonymous1", 44, 44), ("dmColor", 60, 60), ("dmDuplex", 62, 62), ("dmYResolution", 64, 64), ("dmTTOption", 66, 66), ("dmCollate", 68, 68), ("dmFormName", 70, 70), ("dmLogPixels", 102, 102), ("dmBitsPerPel", 104, 104), ("dmPelsWidth", 108, 108), ("dmPelsHeight", 112, 112), ("Anonymous2", 116, 116), ("dmDisplayFrequency", 120, 120), ("dmICMMethod", 124, 124), ("dmICMIntent", 128, 128), ("dmMediaType", 132, 132), ("dmDitherType", 136, 136), ("dmReserved1", 140, 140), ("dmReserved2", 144, 144), ("dmPanningWidth", 148, 148), ("dmPanningHeight", 152, 152)]),
    ("DOCINFOW", 40, 20, &[("cbSize", 0, 0), ("lpszDocName", 8, 4), ("lpszOutput", 16, 8), ("lpszDatatype", 24, 12), ("fwType", 32, 16)]),
    ("PRINTER_INFO_2W", 136, 84, &[("pServerName", 0, 0), ("pPrinterName", 8, 4), ("pShareName", 16, 8), ("pPortName", 24, 12), ("pDriverName", 32, 16), ("pComment", 40, 20), ("pLocation", 48, 24), ("pDevMode", 56, 28), ("pSepFile", 64, 32), ("pPrintProcessor", 72, 36), ("pDatatype", 80, 40), ("pParameters", 88, 44), ("pSecurityDescriptor", 96, 48), ("Attributes", 104, 52), ("Priority", 108, 56), ("DefaultPriority", 112, 60), ("StartTime", 116, 64), ("UntilTime", 120, 68), ("Status", 124, 72), ("cJobs", 128, 76), ("AveragePPM", 132, 80)]),
    ("PRINTER_INFO_4W", 24, 12, &[("pPrinterName", 0, 0), ("pServerName", 8, 4), ("Attributes", 16, 8)]),
    ("BROWSEINFOW", 64, 32, &[("hwndOwner", 0, 0), ("pidlRoot", 8, 4), ("pszDisplayName", 16, 8), ("lpszTitle", 24, 12), ("ulFlags", 32, 16), ("lpfn", 40, 20), ("lParam", 48, 24), ("iImage", 56, 28)]),
    ("MIDIHDR", 112, 64, &[("lpData", 0, 0), ("dwBufferLength", 8, 4), ("dwBytesRecorded", 12, 8), ("dwUser", 16, 12), ("dwFlags", 24, 16), ("lpNext", 28, 20), ("reserved", 36, 24), ("dwOffset", 44, 28), ("dwReserved", 48, 32)]),
    ("MIDIOUTCAPSW", 84, 84, &[("wMid", 0, 0), ("wPid", 2, 2), ("vDriverVersion", 4, 4), ("szPname", 8, 8), ("wTechnology", 72, 72), ("wVoices", 74, 74), ("wNotes", 76, 76), ("wChannelMask", 78, 78), ("dwSupport", 80, 80)]),
    ("MIDIOUTCAPSA", 52, 52, &[("wMid", 0, 0), ("wPid", 2, 2), ("vDriverVersion", 4, 4), ("szPname", 8, 8), ("wTechnology", 40, 40), ("wVoices", 42, 42), ("wNotes", 44, 44), ("wChannelMask", 46, 46), ("dwSupport", 48, 48)]),
    ("MIDIEVENT", 16, 16, &[("dwDeltaTime", 0, 0), ("dwStreamID", 4, 4), ("dwEvent", 8, 8), ("dwParms", 12, 12)]),
    ("DIEFFECT", 80, 56, &[("dwSize", 0, 0), ("dwFlags", 4, 4), ("dwDuration", 8, 8), ("dwSamplePeriod", 12, 12), ("dwGain", 16, 16), ("dwTriggerButton", 20, 20), ("dwTriggerRepeatInterval", 24, 24), ("cAxes", 28, 28), ("rgdwAxes", 32, 32), ("rglDirection", 40, 36), ("lpEnvelope", 48, 40), ("cbTypeSpecificParams", 56, 44), ("lpvTypeSpecificParams", 64, 48), ("dwStartDelay", 72, 52)]),
    ("DIENVELOPE", 20, 20, &[("dwSize", 0, 0), ("dwAttackLevel", 4, 4), ("dwAttackTime", 8, 8), ("dwFadeLevel", 12, 12), ("dwFadeTime", 16, 16)]),
    ("DICONSTANTFORCE", 4, 4, &[("lMagnitude", 0, 0)]),
    ("DIPERIODIC", 16, 16, &[("dwMagnitude", 0, 0), ("lOffset", 4, 4), ("dwPhase", 8, 8), ("dwPeriod", 12, 12)]),
    ("DIRAMPFORCE", 8, 8, &[("lStart", 0, 0), ("lEnd", 4, 4)]),
    ("DICONDITION", 24, 24, &[("lOffset", 0, 0), ("lPositiveCoefficient", 4, 4), ("lNegativeCoefficient", 8, 8), ("dwPositiveSaturation", 12, 12), ("dwNegativeSaturation", 16, 16), ("lDeadBand", 20, 20)]),
    ("DIEFFECTINFOW", 552, 552, &[("dwSize", 0, 0), ("guid", 4, 4), ("dwEffType", 20, 20), ("dwStaticParams", 24, 24), ("dwDynamicParams", 28, 28), ("tszName", 32, 32)]),
    ("DIEFFECTINFOA", 292, 292, &[("dwSize", 0, 0), ("guid", 4, 4), ("dwEffType", 20, 20), ("dwStaticParams", 24, 24), ("dwDynamicParams", 28, 28), ("tszName", 32, 32)]),
    ("DIEFFESCAPE", 40, 24, &[("dwSize", 0, 0), ("dwCommand", 4, 4), ("lpvInBuffer", 8, 8), ("cbInBuffer", 16, 12), ("lpvOutBuffer", 24, 16), ("cbOutBuffer", 32, 20)]),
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
    ("CERT_CHAIN_CONTEXT", 72, 56, &[("cbSize", 0, 0), ("TrustStatus", 4, 4), ("cChain", 12, 12), ("rgpChain", 16, 16), ("cLowerQualityChainContext", 24, 20), ("rgpLowerQualityChainContext", 32, 24), ("fHasRevocationFreshnessTime", 40, 28), ("dwRevocationFreshnessTime", 44, 32), ("dwCreateFlags", 48, 36), ("ChainId", 52, 40)]),
    ("CERT_CHAIN_ELEMENT", 56, 32, &[("cbSize", 0, 0), ("pCertContext", 8, 4), ("TrustStatus", 16, 8), ("pRevocationInfo", 24, 16), ("pIssuanceUsage", 32, 20), ("pApplicationUsage", 40, 24), ("pwszExtendedErrorInfo", 48, 28)]),
    ("CERT_CHAIN_ENGINE_CONFIG", 88, 52, &[("cbSize", 0, 0), ("hRestrictedRoot", 8, 4), ("hRestrictedTrust", 16, 8), ("hRestrictedOther", 24, 12), ("cAdditionalStore", 32, 16), ("rghAdditionalStore", 40, 20), ("dwFlags", 48, 24), ("dwUrlRetrievalTimeout", 52, 28), ("MaximumCachedCertificates", 56, 32), ("CycleDetectionModulus", 60, 36), ("hExclusiveRoot", 64, 40), ("hExclusiveTrustedPeople", 72, 44), ("dwExclusiveFlags", 80, 48)]),
    ("CERT_CHAIN_PARA", 96, 52, &[("cbSize", 0, 0), ("RequestedUsage", 8, 4), ("RequestedIssuancePolicy", 32, 16), ("dwUrlRetrievalTimeout", 56, 28), ("fCheckRevocationFreshnessTime", 60, 32), ("dwRevocationFreshnessTime", 64, 36), ("pftCacheResync", 72, 40), ("pStrongSignPara", 80, 44), ("dwStrongSignFlags", 88, 48)]),
    ("CERT_CHAIN_POLICY_PARA", 16, 12, &[("cbSize", 0, 0), ("dwFlags", 4, 4), ("pvExtraPolicyPara", 8, 8)]),
    ("CERT_CHAIN_POLICY_STATUS", 24, 20, &[("cbSize", 0, 0), ("dwError", 4, 4), ("lChainIndex", 8, 8), ("lElementIndex", 12, 12), ("pvExtraPolicyStatus", 16, 16)]),
    ("CERT_CONTEXT", 40, 20, &[("dwCertEncodingType", 0, 0), ("pbCertEncoded", 8, 4), ("cbCertEncoded", 16, 8), ("pCertInfo", 24, 12), ("hCertStore", 32, 16)]),
    ("CERT_EXTENSION", 32, 16, &[("pszObjId", 0, 0), ("fCritical", 8, 4), ("Value", 16, 8)]),
    ("CERT_INFO", 208, 112, &[("dwVersion", 0, 0), ("SerialNumber", 8, 4), ("SignatureAlgorithm", 24, 12), ("Issuer", 48, 24), ("NotBefore", 64, 32), ("NotAfter", 72, 40), ("Subject", 80, 48), ("SubjectPublicKeyInfo", 96, 56), ("IssuerUniqueId", 144, 80), ("SubjectUniqueId", 168, 92), ("cExtension", 192, 104), ("rgExtension", 200, 108)]),
    ("CERT_PUBLIC_KEY_INFO", 48, 24, &[("Algorithm", 0, 0), ("PublicKey", 24, 12)]),
    ("CERT_SIMPLE_CHAIN", 40, 32, &[("cbSize", 0, 0), ("TrustStatus", 4, 4), ("cElement", 12, 12), ("rgpElement", 16, 16), ("pTrustListInfo", 24, 20), ("fHasRevocationFreshnessTime", 32, 24), ("dwRevocationFreshnessTime", 36, 28)]),
    ("CERT_TRUST_STATUS", 8, 8, &[("dwErrorStatus", 0, 0), ("dwInfoStatus", 4, 4)]),
    ("CERT_USAGE_MATCH", 24, 12, &[("dwType", 0, 0), ("Usage", 8, 4)]),
    ("CRYPT_ALGORITHM_IDENTIFIER", 24, 12, &[("pszObjId", 0, 0), ("Parameters", 8, 4)]),
    ("CRYPT_BIT_BLOB", 24, 12, &[("cbData", 0, 0), ("pbData", 8, 4), ("cUnusedBits", 16, 8)]),
    ("CRYPT_INTEGER_BLOB", 16, 8, &[("cbData", 0, 0), ("pbData", 8, 4)]),
    ("CTL_USAGE", 16, 8, &[("cUsageIdentifier", 0, 0), ("rgpszUsageIdentifier", 8, 4)]),
    ("HTTPSPolicyCallbackData", 24, 16, &[("Anonymous", 0, 0), ("dwAuthType", 4, 4), ("fdwChecks", 8, 8), ("pwszServerName", 16, 12)]),
    ("INTERNET_ASYNC_RESULT", 16, 8, &[("dwResult", 0, 0), ("dwError", 8, 4)]),
    ("INTERNET_BUFFERSW", 56, 40, &[("dwStructSize", 0, 0), ("Next", 8, 4), ("lpcszHeader", 16, 8), ("dwHeadersLength", 24, 12), ("dwHeadersTotal", 28, 16), ("lpvBuffer", 32, 20), ("dwBufferLength", 40, 24), ("dwBufferTotal", 44, 28), ("dwOffsetLow", 48, 32), ("dwOffsetHigh", 52, 36)]),
    ("INTERNET_PER_CONN_OPTIONW", 16, 12, &[("dwOption", 0, 0), ("Value", 8, 4)]),
    ("INTERNET_PER_CONN_OPTIONW_0", 8, 8, &[("dwValue", 0, 0), ("pszValue", 0, 0), ("ftValue", 0, 0)]),
    ("INTERNET_PER_CONN_OPTION_LISTW", 32, 20, &[("dwSize", 0, 0), ("pszConnection", 8, 4), ("dwOptionCount", 16, 8), ("dwOptionError", 20, 12), ("pOptions", 24, 16)]),
    ("INTERNET_PROXY_INFO", 24, 12, &[("dwAccessType", 0, 0), ("lpszProxy", 8, 4), ("lpszProxyBypass", 16, 8)]),
    ("SCHANNEL_CRED", 80, 56, &[("dwVersion", 0, 0), ("cCreds", 4, 4), ("paCred", 8, 8), ("hRootStore", 16, 12), ("cMappers", 24, 16), ("aphMappers", 32, 20), ("cSupportedAlgs", 40, 24), ("palgSupportedAlgs", 48, 28), ("grbitEnabledProtocols", 56, 32), ("dwMinimumCipherStrength", 60, 36), ("dwMaximumCipherStrength", 64, 40), ("dwSessionLifespan", 68, 44), ("dwFlags", 72, 48), ("dwCredFormat", 76, 52)]),
    ("SCH_CREDENTIALS", 72, 44, &[("dwVersion", 0, 0), ("dwCredFormat", 4, 4), ("cCreds", 8, 8), ("paCred", 16, 12), ("hRootStore", 24, 16), ("cMappers", 32, 20), ("aphMappers", 40, 24), ("dwSessionLifespan", 48, 28), ("dwFlags", 52, 32), ("cTlsParameters", 56, 36), ("pTlsParameters", 64, 40)]),
    ("SecBuffer", 16, 12, &[("cbBuffer", 0, 0), ("BufferType", 4, 4), ("pvBuffer", 8, 8)]),
    ("SecBufferDesc", 16, 12, &[("ulVersion", 0, 0), ("cBuffers", 4, 4), ("pBuffers", 8, 8)]),
    ("SecPkgContext_ApplicationProtocol", 264, 264, &[("ProtoNegoStatus", 0, 0), ("ProtoNegoExt", 4, 4), ("ProtocolIdSize", 8, 8), ("ProtocolId", 9, 9)]),
    ("SecPkgContext_CipherInfo", 680, 680, &[("dwVersion", 0, 0), ("dwProtocol", 4, 4), ("dwCipherSuite", 8, 8), ("dwBaseCipherSuite", 12, 12), ("szCipherSuite", 16, 16), ("szCipher", 144, 144), ("dwCipherLen", 272, 272), ("dwCipherBlockLen", 276, 276), ("szHash", 280, 280), ("dwHashLen", 408, 408), ("szExchange", 412, 412), ("dwMinExchangeLen", 540, 540), ("dwMaxExchangeLen", 544, 544), ("szCertificate", 548, 548), ("dwKeyType", 676, 676)]),
    ("SecPkgContext_ConnectionInfo", 28, 28, &[("dwProtocol", 0, 0), ("aiCipher", 4, 4), ("dwCipherStrength", 8, 8), ("aiHash", 12, 12), ("dwHashStrength", 16, 16), ("aiExch", 20, 20), ("dwExchStrength", 24, 24)]),
    ("SecPkgContext_Sizes", 16, 16, &[("cbMaxToken", 0, 0), ("cbMaxSignature", 4, 4), ("cbBlockSize", 8, 8), ("cbSecurityTrailer", 12, 12)]),
    ("SecPkgContext_StreamSizes", 20, 20, &[("cbHeader", 0, 0), ("cbTrailer", 4, 4), ("cbMaximumMessage", 8, 8), ("cBuffers", 12, 12), ("cbBlockSize", 16, 16)]),
    ("SecPkgInfoW", 32, 20, &[("fCapabilities", 0, 0), ("wVersion", 4, 4), ("wRPCID", 6, 6), ("cbMaxToken", 8, 8), ("Name", 16, 12), ("Comment", 24, 16)]),
    ("SecurityFunctionTableW", 256, 128, &[("dwVersion", 0, 0), ("EnumerateSecurityPackagesW", 8, 4), ("QueryCredentialsAttributesW", 16, 8), ("AcquireCredentialsHandleW", 24, 12), ("FreeCredentialsHandle", 32, 16), ("Reserved2", 40, 20), ("InitializeSecurityContextW", 48, 24), ("AcceptSecurityContext", 56, 28), ("CompleteAuthToken", 64, 32), ("DeleteSecurityContext", 72, 36), ("ApplyControlToken", 80, 40), ("QueryContextAttributesW", 88, 44), ("ImpersonateSecurityContext", 96, 48), ("RevertSecurityContext", 104, 52), ("MakeSignature", 112, 56), ("VerifySignature", 120, 60), ("FreeContextBuffer", 128, 64), ("QuerySecurityPackageInfoW", 136, 68), ("Reserved3", 144, 72), ("Reserved4", 152, 76), ("ExportSecurityContext", 160, 80), ("ImportSecurityContextW", 168, 84), ("AddCredentialsW", 176, 88), ("Reserved8", 184, 92), ("QuerySecurityContextToken", 192, 96), ("EncryptMessage", 200, 100), ("DecryptMessage", 208, 104), ("SetContextAttributesW", 216, 108), ("SetCredentialsAttributesW", 224, 112), ("ChangeAccountPasswordW", 232, 116), ("QueryContextAttributesExW", 240, 120), ("QueryCredentialsAttributesExW", 248, 124)]),
    ("TLS_PARAMETERS", 40, 24, &[("cAlpnIds", 0, 0), ("rgstrAlpnIds", 8, 4), ("grbitDisabledProtocols", 16, 8), ("cDisabledCrypto", 20, 12), ("pDisabledCrypto", 24, 16), ("dwFlags", 32, 20)]),
    ("URL_COMPONENTS", 104, 60, &[("dwStructSize", 0, 0), ("lpszScheme", 8, 4), ("dwSchemeLength", 16, 8), ("nScheme", 20, 12), ("lpszHostName", 24, 16), ("dwHostNameLength", 32, 20), ("nPort", 36, 24), ("lpszUserName", 40, 28), ("dwUserNameLength", 48, 32), ("lpszPassword", 56, 36), ("dwPasswordLength", 64, 40), ("lpszUrlPath", 72, 44), ("dwUrlPathLength", 80, 48), ("lpszExtraInfo", 88, 52), ("dwExtraInfoLength", 96, 56)]),
    ("URL_COMPONENTSW", 104, 60, &[("dwStructSize", 0, 0), ("lpszScheme", 8, 4), ("dwSchemeLength", 16, 8), ("nScheme", 20, 12), ("lpszHostName", 24, 16), ("dwHostNameLength", 32, 20), ("nPort", 36, 24), ("lpszUserName", 40, 28), ("dwUserNameLength", 48, 32), ("lpszPassword", 56, 36), ("dwPasswordLength", 64, 40), ("lpszUrlPath", 72, 44), ("dwUrlPathLength", 80, 48), ("lpszExtraInfo", 88, 52), ("dwExtraInfoLength", 96, 56)]),
    ("WINHTTP_ASYNC_RESULT", 16, 8, &[("dwResult", 0, 0), ("dwError", 8, 4)]),
    ("WINHTTP_CURRENT_USER_IE_PROXY_CONFIG", 32, 16, &[("fAutoDetect", 0, 0), ("lpszAutoConfigUrl", 8, 4), ("lpszProxy", 16, 8), ("lpszProxyBypass", 24, 12)]),
    ("WINHTTP_PROXY_INFO", 24, 12, &[("dwAccessType", 0, 0), ("lpszProxy", 8, 4), ("lpszProxyBypass", 16, 8)]),
    ("CRYPTPROTECT_PROMPTSTRUCT", 24, 16, &[("cbSize", 0, 0), ("dwPromptFlags", 4, 4), ("hwndApp", 8, 8), ("szPrompt", 16, 12)]),
    ("CONTEXT", 1232, 716, &[("P1Home", 0, 0), ("P2Home", 8, 0), ("P3Home", 16, 0), ("P4Home", 24, 0), ("P5Home", 32, 0), ("P6Home", 40, 0), ("ContextFlags", 48, 0), ("MxCsr", 52, 0), ("SegCs", 56, 188), ("SegDs", 58, 152), ("SegEs", 60, 148), ("SegFs", 62, 144), ("SegGs", 64, 140), ("SegSs", 66, 200), ("EFlags", 68, 192), ("Dr0", 72, 4), ("Dr1", 80, 8), ("Dr2", 88, 12), ("Dr3", 96, 16), ("Dr6", 104, 20), ("Dr7", 112, 24), ("Rax", 120, 0), ("Rcx", 128, 0), ("Rdx", 136, 0), ("Rbx", 144, 0), ("Rsp", 152, 0), ("Rbp", 160, 0), ("Rsi", 168, 0), ("Rdi", 176, 0), ("R8", 184, 0), ("R9", 192, 0), ("R10", 200, 0), ("R11", 208, 0), ("R12", 216, 0), ("R13", 224, 0), ("R14", 232, 0), ("R15", 240, 0), ("Rip", 248, 0), ("Anonymous", 256, 0), ("VectorRegister", 768, 0), ("VectorControl", 1184, 0), ("DebugControl", 1192, 0), ("LastBranchToRip", 1200, 0), ("LastBranchFromRip", 1208, 0), ("LastExceptionToRip", 1216, 0), ("LastExceptionFromRip", 1224, 0)]),
    ("WOW64_CONTEXT", 716, 716, &[("ContextFlags", 0, 0), ("Dr0", 4, 4), ("Dr1", 8, 8), ("Dr2", 12, 12), ("Dr3", 16, 16), ("Dr6", 20, 20), ("Dr7", 24, 24), ("FloatSave", 28, 28), ("SegGs", 140, 140), ("SegFs", 144, 144), ("SegEs", 148, 148), ("SegDs", 152, 152), ("Edi", 156, 156), ("Esi", 160, 160), ("Ebx", 164, 164), ("Edx", 168, 168), ("Ecx", 172, 172), ("Eax", 176, 176), ("Ebp", 180, 180), ("Eip", 184, 184), ("SegCs", 188, 188), ("EFlags", 192, 192), ("Esp", 196, 196), ("SegSs", 200, 200), ("ExtendedRegisters", 204, 204)]),
];

/// The numbers of the parts of windows (comctl32).
pub mod ui {
    pub const LVS_ALIGNLEFT: u32 = 2048;
    pub const LVS_ALIGNMASK: u32 = 3072;
    pub const LVS_ALIGNTOP: u32 = 0;
    pub const LVS_AUTOARRANGE: u32 = 256;
    pub const LVS_EDITLABELS: u32 = 512;
    pub const LVS_EX_AUTOAUTOARRANGE: u32 = 16777216;
    pub const LVS_EX_AUTOCHECKSELECT: u32 = 134217728;
    pub const LVS_EX_AUTOSIZECOLUMNS: u32 = 268435456;
    pub const LVS_EX_BORDERSELECT: u32 = 32768;
    pub const LVS_EX_CHECKBOXES: u32 = 4;
    pub const LVS_EX_COLUMNOVERFLOW: u32 = 2147483648;
    pub const LVS_EX_COLUMNSNAPPOINTS: u32 = 1073741824;
    pub const LVS_EX_DOUBLEBUFFER: u32 = 65536;
    pub const LVS_EX_FLATSB: u32 = 256;
    pub const LVS_EX_FULLROWSELECT: u32 = 32;
    pub const LVS_EX_GRIDLINES: u32 = 1;
    pub const LVS_EX_HEADERDRAGDROP: u32 = 16;
    pub const LVS_EX_HEADERINALLVIEWS: u32 = 33554432;
    pub const LVS_EX_HIDELABELS: u32 = 131072;
    pub const LVS_EX_INFOTIP: u32 = 1024;
    pub const LVS_EX_JUSTIFYCOLUMNS: u32 = 2097152;
    pub const LVS_EX_LABELTIP: u32 = 16384;
    pub const LVS_EX_MULTIWORKAREAS: u32 = 8192;
    pub const LVS_EX_ONECLICKACTIVATE: u32 = 64;
    pub const LVS_EX_REGIONAL: u32 = 512;
    pub const LVS_EX_SIMPLESELECT: u32 = 1048576;
    pub const LVS_EX_SINGLEROW: u32 = 262144;
    pub const LVS_EX_SNAPTOGRID: u32 = 524288;
    pub const LVS_EX_SUBITEMIMAGES: u32 = 2;
    pub const LVS_EX_TRACKSELECT: u32 = 8;
    pub const LVS_EX_TRANSPARENTBKGND: u32 = 4194304;
    pub const LVS_EX_TRANSPARENTSHADOWTEXT: u32 = 8388608;
    pub const LVS_EX_TWOCLICKACTIVATE: u32 = 128;
    pub const LVS_EX_UNDERLINECOLD: u32 = 4096;
    pub const LVS_EX_UNDERLINEHOT: u32 = 2048;
    pub const LVS_ICON: u32 = 0;
    pub const LVS_LIST: u32 = 3;
    pub const LVS_NOCOLUMNHEADER: u32 = 16384;
    pub const LVS_NOLABELWRAP: u32 = 128;
    pub const LVS_NOSCROLL: u32 = 8192;
    pub const LVS_NOSORTHEADER: u32 = 32768;
    pub const LVS_OWNERDATA: u32 = 4096;
    pub const LVS_OWNERDRAWFIXED: u32 = 1024;
    pub const LVS_REPORT: u32 = 1;
    pub const LVS_SHAREIMAGELISTS: u32 = 64;
    pub const LVS_SHOWSELALWAYS: u32 = 8;
    pub const LVS_SINGLESEL: u32 = 4;
    pub const LVS_SMALLICON: u32 = 2;
    pub const LVS_SORTASCENDING: u32 = 16;
    pub const LVS_SORTDESCENDING: u32 = 32;
    pub const LVS_TYPEMASK: u32 = 3;
    pub const LVS_TYPESTYLEMASK: u32 = 64512;
    pub const LVIF_COLFMT: u32 = 65536;
    pub const LVIF_COLUMNS: u32 = 512;
    pub const LVIF_DI_SETITEM: u32 = 4096;
    pub const LVIF_GROUPID: u32 = 256;
    pub const LVIF_IMAGE: u32 = 2;
    pub const LVIF_INDENT: u32 = 16;
    pub const LVIF_NORECOMPUTE: u32 = 2048;
    pub const LVIF_PARAM: u32 = 4;
    pub const LVIF_STATE: u32 = 8;
    pub const LVIF_TEXT: u32 = 1;
    pub const LVIS_ACTIVATING: u32 = 32;
    pub const LVIS_CUT: u32 = 4;
    pub const LVIS_DROPHILITED: u32 = 8;
    pub const LVIS_FOCUSED: u32 = 1;
    pub const LVIS_GLOW: u32 = 16;
    pub const LVIS_OVERLAYMASK: u32 = 3840;
    pub const LVIS_SELECTED: u32 = 2;
    pub const LVIS_STATEIMAGEMASK: u32 = 61440;
    pub const LVCF_DEFAULTWIDTH: u32 = 128;
    pub const LVCF_FMT: u32 = 1;
    pub const LVCF_IDEALWIDTH: u32 = 256;
    pub const LVCF_IMAGE: u32 = 16;
    pub const LVCF_MINWIDTH: u32 = 64;
    pub const LVCF_ORDER: u32 = 32;
    pub const LVCF_SUBITEM: u32 = 8;
    pub const LVCF_TEXT: u32 = 4;
    pub const LVCF_WIDTH: u32 = 2;
    pub const LVCFMT_BITMAP_ON_RIGHT: u32 = 4096;
    pub const LVCFMT_CENTER: u32 = 2;
    pub const LVCFMT_COL_HAS_IMAGES: u32 = 32768;
    pub const LVCFMT_FILL: u32 = 2097152;
    pub const LVCFMT_FIXED_RATIO: u32 = 524288;
    pub const LVCFMT_FIXED_WIDTH: u32 = 256;
    pub const LVCFMT_IMAGE: u32 = 2048;
    pub const LVCFMT_JUSTIFYMASK: u32 = 3;
    pub const LVCFMT_LEFT: u32 = 0;
    pub const LVCFMT_LINE_BREAK: u32 = 1048576;
    pub const LVCFMT_NO_DPI_SCALE: u32 = 262144;
    pub const LVCFMT_NO_TITLE: u32 = 8388608;
    pub const LVCFMT_RIGHT: u32 = 1;
    pub const LVCFMT_SPLITBUTTON: u32 = 16777216;
    pub const LVCFMT_TILE_PLACEMENTMASK: u32 = 3145728;
    pub const LVCFMT_WRAP: u32 = 4194304;
    pub const LVNI_ABOVE: u32 = 256;
    pub const LVNI_ALL: u32 = 0;
    pub const LVNI_BELOW: u32 = 512;
    pub const LVNI_CUT: u32 = 4;
    pub const LVNI_DROPHILITED: u32 = 8;
    pub const LVNI_FOCUSED: u32 = 1;
    pub const LVNI_PREVIOUS: u32 = 32;
    pub const LVNI_SAMEGROUPONLY: u32 = 128;
    pub const LVNI_SELECTED: u32 = 2;
    pub const LVNI_TOLEFT: u32 = 1024;
    pub const LVNI_TORIGHT: u32 = 2048;
    pub const LVNI_VISIBLEONLY: u32 = 64;
    pub const LVNI_VISIBLEORDER: u32 = 16;
    pub const LVHT_ABOVE: u32 = 8;
    pub const LVHT_BELOW: u32 = 16;
    pub const LVHT_EX_FOOTER: u32 = 134217728;
    pub const LVHT_EX_GROUP: u32 = 4076863488;
    pub const LVHT_EX_GROUP_BACKGROUND: u32 = 2147483648;
    pub const LVHT_EX_GROUP_COLLAPSE: u32 = 1073741824;
    pub const LVHT_EX_GROUP_FOOTER: u32 = 536870912;
    pub const LVHT_EX_GROUP_HEADER: u32 = 268435456;
    pub const LVHT_EX_GROUP_STATEICON: u32 = 16777216;
    pub const LVHT_EX_GROUP_SUBSETLINK: u32 = 33554432;
    pub const LVHT_EX_ONCONTENTS: u32 = 67108864;
    pub const LVHT_NOWHERE: u32 = 1;
    pub const LVHT_ONITEMICON: u32 = 2;
    pub const LVHT_ONITEMLABEL: u32 = 4;
    pub const LVHT_ONITEMSTATEICON: u32 = 8;
    pub const LVHT_TOLEFT: u32 = 64;
    pub const LVHT_TORIGHT: u32 = 32;
    pub const LVIR_BOUNDS: u32 = 0;
    pub const LVIR_ICON: u32 = 1;
    pub const LVIR_LABEL: u32 = 2;
    pub const LVIR_SELECTBOUNDS: u32 = 3;
    pub const LVSIL_GROUPHEADER: u32 = 3;
    pub const LVSIL_NORMAL: u32 = 0;
    pub const LVSIL_SMALL: u32 = 1;
    pub const LVSIL_STATE: u32 = 2;
    pub const LVSCW_AUTOSIZE: u32 = 4294967295;
    pub const LVSCW_AUTOSIZE_USEHEADER: u32 = 4294967294;
    pub const LVSICF_NOINVALIDATEALL: u32 = 1;
    pub const LVSICF_NOSCROLL: u32 = 2;
    pub const LVFI_NEARESTXY: u32 = 64;
    pub const LVFI_PARAM: u32 = 1;
    pub const LVFI_PARTIAL: u32 = 8;
    pub const LVFI_STRING: u32 = 2;
    pub const LVFI_SUBSTRING: u32 = 4;
    pub const LVFI_WRAP: u32 = 32;
    pub const LVN_BEGINDRAG: u32 = 4294967187;
    pub const LVN_BEGINLABELEDIT: u32 = 4294967121;
    pub const LVN_BEGINLABELEDITA: u32 = 4294967191;
    pub const LVN_BEGINLABELEDITW: u32 = 4294967121;
    pub const LVN_BEGINRDRAG: u32 = 4294967185;
    pub const LVN_BEGINSCROLL: u32 = 4294967116;
    pub const LVN_COLUMNCLICK: u32 = 4294967188;
    pub const LVN_COLUMNDROPDOWN: u32 = 4294967132;
    pub const LVN_COLUMNOVERFLOWCLICK: u32 = 4294967130;
    pub const LVN_DELETEALLITEMS: u32 = 4294967192;
    pub const LVN_DELETEITEM: u32 = 4294967193;
    pub const LVN_ENDLABELEDIT: u32 = 4294967120;
    pub const LVN_ENDLABELEDITA: u32 = 4294967190;
    pub const LVN_ENDLABELEDITW: u32 = 4294967120;
    pub const LVN_ENDSCROLL: u32 = 4294967115;
    pub const LVN_FIRST: u32 = 4294967196;
    pub const LVN_GETDISPINFO: u32 = 4294967119;
    pub const LVN_GETDISPINFOA: u32 = 4294967146;
    pub const LVN_GETDISPINFOW: u32 = 4294967119;
    pub const LVN_GETEMPTYMARKUP: u32 = 4294967109;
    pub const LVN_GETINFOTIP: u32 = 4294967138;
    pub const LVN_GETINFOTIPA: u32 = 4294967139;
    pub const LVN_GETINFOTIPW: u32 = 4294967138;
    pub const LVN_HOTTRACK: u32 = 4294967175;
    pub const LVN_INCREMENTALSEARCH: u32 = 4294967133;
    pub const LVN_INCREMENTALSEARCHA: u32 = 4294967134;
    pub const LVN_INCREMENTALSEARCHW: u32 = 4294967133;
    pub const LVN_INSERTITEM: u32 = 4294967194;
    pub const LVN_ITEMACTIVATE: u32 = 4294967182;
    pub const LVN_ITEMCHANGED: u32 = 4294967195;
    pub const LVN_ITEMCHANGING: u32 = 4294967196;
    pub const LVN_KEYDOWN: u32 = 4294967141;
    pub const LVN_LAST: u32 = 4294967097;
    pub const LVN_LINKCLICK: u32 = 4294967112;
    pub const LVN_MARQUEEBEGIN: u32 = 4294967140;
    pub const LVN_ODCACHEHINT: u32 = 4294967183;
    pub const LVN_ODFINDITEM: u32 = 4294967117;
    pub const LVN_ODFINDITEMA: u32 = 4294967144;
    pub const LVN_ODFINDITEMW: u32 = 4294967117;
    pub const LVN_ODSTATECHANGED: u32 = 4294967181;
    pub const LVN_SETDISPINFO: u32 = 4294967118;
    pub const LVN_SETDISPINFOA: u32 = 4294967145;
    pub const LVN_SETDISPINFOW: u32 = 4294967118;
    pub const LVM_APPROXIMATEVIEWRECT: u32 = 4160;
    pub const LVM_ARRANGE: u32 = 4118;
    pub const LVM_CANCELEDITLABEL: u32 = 4275;
    pub const LVM_CREATEDRAGIMAGE: u32 = 4129;
    pub const LVM_DELETEALLITEMS: u32 = 4105;
    pub const LVM_DELETECOLUMN: u32 = 4124;
    pub const LVM_DELETEITEM: u32 = 4104;
    pub const LVM_EDITLABEL: u32 = 4214;
    pub const LVM_EDITLABELA: u32 = 4119;
    pub const LVM_EDITLABELW: u32 = 4214;
    pub const LVM_ENABLEGROUPVIEW: u32 = 4253;
    pub const LVM_ENSUREVISIBLE: u32 = 4115;
    pub const LVM_FINDITEM: u32 = 4179;
    pub const LVM_FINDITEMA: u32 = 4109;
    pub const LVM_FINDITEMW: u32 = 4179;
    pub const LVM_FIRST: u32 = 4096;
    pub const LVM_GETBKCOLOR: u32 = 4096;
    pub const LVM_GETBKIMAGE: u32 = 4235;
    pub const LVM_GETBKIMAGEA: u32 = 4165;
    pub const LVM_GETBKIMAGEW: u32 = 4235;
    pub const LVM_GETCALLBACKMASK: u32 = 4106;
    pub const LVM_GETCOLUMN: u32 = 4191;
    pub const LVM_GETCOLUMNA: u32 = 4121;
    pub const LVM_GETCOLUMNORDERARRAY: u32 = 4155;
    pub const LVM_GETCOLUMNW: u32 = 4191;
    pub const LVM_GETCOLUMNWIDTH: u32 = 4125;
    pub const LVM_GETCOUNTPERPAGE: u32 = 4136;
    pub const LVM_GETEDITCONTROL: u32 = 4120;
    pub const LVM_GETEMPTYTEXT: u32 = 4300;
    pub const LVM_GETEXTENDEDLISTVIEWSTYLE: u32 = 4151;
    pub const LVM_GETFOCUSEDGROUP: u32 = 4189;
    pub const LVM_GETFOOTERINFO: u32 = 4302;
    pub const LVM_GETFOOTERITEM: u32 = 4304;
    pub const LVM_GETFOOTERITEMRECT: u32 = 4303;
    pub const LVM_GETFOOTERRECT: u32 = 4301;
    pub const LVM_GETGROUPCOUNT: u32 = 4248;
    pub const LVM_GETGROUPINFO: u32 = 4245;
    pub const LVM_GETGROUPINFOBYINDEX: u32 = 4249;
    pub const LVM_GETGROUPMETRICS: u32 = 4252;
    pub const LVM_GETGROUPRECT: u32 = 4194;
    pub const LVM_GETGROUPSTATE: u32 = 4188;
    pub const LVM_GETHEADER: u32 = 4127;
    pub const LVM_GETHOTCURSOR: u32 = 4159;
    pub const LVM_GETHOTITEM: u32 = 4157;
    pub const LVM_GETHOVERTIME: u32 = 4168;
    pub const LVM_GETIMAGELIST: u32 = 4098;
    pub const LVM_GETINSERTMARK: u32 = 4263;
    pub const LVM_GETINSERTMARKCOLOR: u32 = 4267;
    pub const LVM_GETINSERTMARKRECT: u32 = 4265;
    pub const LVM_GETISEARCHSTRING: u32 = 4213;
    pub const LVM_GETISEARCHSTRINGA: u32 = 4148;
    pub const LVM_GETISEARCHSTRINGW: u32 = 4213;
    pub const LVM_GETITEM: u32 = 4171;
    pub const LVM_GETITEMA: u32 = 4101;
    pub const LVM_GETITEMCOUNT: u32 = 4100;
    pub const LVM_GETITEMINDEXRECT: u32 = 4305;
    pub const LVM_GETITEMPOSITION: u32 = 4112;
    pub const LVM_GETITEMRECT: u32 = 4110;
    pub const LVM_GETITEMSPACING: u32 = 4147;
    pub const LVM_GETITEMSTATE: u32 = 4140;
    pub const LVM_GETITEMTEXT: u32 = 4211;
    pub const LVM_GETITEMTEXTA: u32 = 4141;
    pub const LVM_GETITEMTEXTW: u32 = 4211;
    pub const LVM_GETITEMW: u32 = 4171;
    pub const LVM_GETNEXTITEM: u32 = 4108;
    pub const LVM_GETNEXTITEMINDEX: u32 = 4307;
    pub const LVM_GETNUMBEROFWORKAREAS: u32 = 4169;
    pub const LVM_GETORIGIN: u32 = 4137;
    pub const LVM_GETOUTLINECOLOR: u32 = 4272;
    pub const LVM_GETSELECTEDCOLUMN: u32 = 4270;
    pub const LVM_GETSELECTEDCOUNT: u32 = 4146;
    pub const LVM_GETSELECTIONMARK: u32 = 4162;
    pub const LVM_GETSTRINGWIDTH: u32 = 4183;
    pub const LVM_GETSTRINGWIDTHA: u32 = 4113;
    pub const LVM_GETSTRINGWIDTHW: u32 = 4183;
    pub const LVM_GETSUBITEMRECT: u32 = 4152;
    pub const LVM_GETTEXTBKCOLOR: u32 = 4133;
    pub const LVM_GETTEXTCOLOR: u32 = 4131;
    pub const LVM_GETTILEINFO: u32 = 4261;
    pub const LVM_GETTILEVIEWINFO: u32 = 4259;
    pub const LVM_GETTOOLTIPS: u32 = 4174;
    pub const LVM_GETTOPINDEX: u32 = 4135;
    pub const LVM_GETUNICODEFORMAT: u32 = 8198;
    pub const LVM_GETVIEW: u32 = 4239;
    pub const LVM_GETVIEWRECT: u32 = 4130;
    pub const LVM_GETWORKAREAS: u32 = 4166;
    pub const LVM_HASGROUP: u32 = 4257;
    pub const LVM_HITTEST: u32 = 4114;
    pub const LVM_INSERTCOLUMN: u32 = 4193;
    pub const LVM_INSERTCOLUMNA: u32 = 4123;
    pub const LVM_INSERTCOLUMNW: u32 = 4193;
    pub const LVM_INSERTGROUP: u32 = 4241;
    pub const LVM_INSERTGROUPSORTED: u32 = 4255;
    pub const LVM_INSERTITEM: u32 = 4173;
    pub const LVM_INSERTITEMA: u32 = 4103;
    pub const LVM_INSERTITEMW: u32 = 4173;
    pub const LVM_INSERTMARKHITTEST: u32 = 4264;
    pub const LVM_ISGROUPVIEWENABLED: u32 = 4271;
    pub const LVM_ISITEMVISIBLE: u32 = 4278;
    pub const LVM_MAPIDTOINDEX: u32 = 4277;
    pub const LVM_MAPINDEXTOID: u32 = 4276;
    pub const LVM_MOVEGROUP: u32 = 4247;
    pub const LVM_MOVEITEMTOGROUP: u32 = 4250;
    pub const LVM_REDRAWITEMS: u32 = 4117;
    pub const LVM_REMOVEALLGROUPS: u32 = 4256;
    pub const LVM_REMOVEGROUP: u32 = 4246;
    pub const LVM_SCROLL: u32 = 4116;
    pub const LVM_SETBKCOLOR: u32 = 4097;
    pub const LVM_SETBKIMAGE: u32 = 4234;
    pub const LVM_SETBKIMAGEA: u32 = 4164;
    pub const LVM_SETBKIMAGEW: u32 = 4234;
    pub const LVM_SETCALLBACKMASK: u32 = 4107;
    pub const LVM_SETCOLUMN: u32 = 4192;
    pub const LVM_SETCOLUMNA: u32 = 4122;
    pub const LVM_SETCOLUMNORDERARRAY: u32 = 4154;
    pub const LVM_SETCOLUMNW: u32 = 4192;
    pub const LVM_SETCOLUMNWIDTH: u32 = 4126;
    pub const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = 4150;
    pub const LVM_SETGROUPINFO: u32 = 4243;
    pub const LVM_SETGROUPMETRICS: u32 = 4251;
    pub const LVM_SETHOTCURSOR: u32 = 4158;
    pub const LVM_SETHOTITEM: u32 = 4156;
    pub const LVM_SETHOVERTIME: u32 = 4167;
    pub const LVM_SETICONSPACING: u32 = 4149;
    pub const LVM_SETIMAGELIST: u32 = 4099;
    pub const LVM_SETINFOTIP: u32 = 4269;
    pub const LVM_SETINSERTMARK: u32 = 4262;
    pub const LVM_SETINSERTMARKCOLOR: u32 = 4266;
    pub const LVM_SETITEM: u32 = 4172;
    pub const LVM_SETITEMA: u32 = 4102;
    pub const LVM_SETITEMCOUNT: u32 = 4143;
    pub const LVM_SETITEMINDEXSTATE: u32 = 4306;
    pub const LVM_SETITEMPOSITION: u32 = 4111;
    pub const LVM_SETITEMPOSITION32: u32 = 4145;
    pub const LVM_SETITEMSTATE: u32 = 4139;
    pub const LVM_SETITEMTEXT: u32 = 4212;
    pub const LVM_SETITEMTEXTA: u32 = 4142;
    pub const LVM_SETITEMTEXTW: u32 = 4212;
    pub const LVM_SETITEMW: u32 = 4172;
    pub const LVM_SETOUTLINECOLOR: u32 = 4273;
    pub const LVM_SETSELECTEDCOLUMN: u32 = 4236;
    pub const LVM_SETSELECTIONMARK: u32 = 4163;
    pub const LVM_SETTEXTBKCOLOR: u32 = 4134;
    pub const LVM_SETTEXTCOLOR: u32 = 4132;
    pub const LVM_SETTILEINFO: u32 = 4260;
    pub const LVM_SETTILEVIEWINFO: u32 = 4258;
    pub const LVM_SETTOOLTIPS: u32 = 4170;
    pub const LVM_SETUNICODEFORMAT: u32 = 8197;
    pub const LVM_SETVIEW: u32 = 4238;
    pub const LVM_SETWORKAREAS: u32 = 4161;
    pub const LVM_SORTGROUPS: u32 = 4254;
    pub const LVM_SORTITEMS: u32 = 4144;
    pub const LVM_SORTITEMSEX: u32 = 4177;
    pub const LVM_SUBITEMHITTEST: u32 = 4153;
    pub const LVM_UPDATE: u32 = 4138;
    pub const LV_VIEW_DETAILS: u32 = 1;
    pub const LV_VIEW_ICON: u32 = 0;
    pub const LV_VIEW_LIST: u32 = 3;
    pub const LV_VIEW_MAX: u32 = 4;
    pub const LV_VIEW_SMALLICON: u32 = 2;
    pub const LV_VIEW_TILE: u32 = 4;
    pub const HDS_BUTTONS: u32 = 2;
    pub const HDS_CHECKBOXES: u32 = 1024;
    pub const HDS_DRAGDROP: u32 = 64;
    pub const HDS_FILTERBAR: u32 = 256;
    pub const HDS_FLAT: u32 = 512;
    pub const HDS_FULLDRAG: u32 = 128;
    pub const HDS_HIDDEN: u32 = 8;
    pub const HDS_HORZ: u32 = 0;
    pub const HDS_HOTTRACK: u32 = 4;
    pub const HDS_NOSIZING: u32 = 2048;
    pub const HDS_OVERFLOW: u32 = 4096;
    pub const HDI_BITMAP: u32 = 16;
    pub const HDI_DI_SETITEM: u32 = 64;
    pub const HDI_FILTER: u32 = 256;
    pub const HDI_FORMAT: u32 = 4;
    pub const HDI_HEIGHT: u32 = 1;
    pub const HDI_IMAGE: u32 = 32;
    pub const HDI_LPARAM: u32 = 8;
    pub const HDI_ORDER: u32 = 128;
    pub const HDI_STATE: u32 = 512;
    pub const HDI_TEXT: u32 = 2;
    pub const HDI_WIDTH: u32 = 1;
    pub const HDF_BITMAP: u32 = 8192;
    pub const HDF_BITMAP_ON_RIGHT: u32 = 4096;
    pub const HDF_CENTER: u32 = 2;
    pub const HDF_CHECKBOX: u32 = 64;
    pub const HDF_CHECKED: u32 = 128;
    pub const HDF_FIXEDWIDTH: u32 = 256;
    pub const HDF_IMAGE: u32 = 2048;
    pub const HDF_JUSTIFYMASK: u32 = 3;
    pub const HDF_LEFT: u32 = 0;
    pub const HDF_OWNERDRAW: u32 = 32768;
    pub const HDF_RIGHT: u32 = 1;
    pub const HDF_RTLREADING: u32 = 4;
    pub const HDF_SORTDOWN: u32 = 512;
    pub const HDF_SORTUP: u32 = 1024;
    pub const HDF_SPLITBUTTON: u32 = 16777216;
    pub const HDF_STRING: u32 = 16384;
    pub const HHT_ABOVE: u32 = 256;
    pub const HHT_BELOW: u32 = 512;
    pub const HHT_NOWHERE: u32 = 1;
    pub const HHT_ONDIVIDER: u32 = 4;
    pub const HHT_ONDIVOPEN: u32 = 8;
    pub const HHT_ONDROPDOWN: u32 = 8192;
    pub const HHT_ONFILTER: u32 = 16;
    pub const HHT_ONFILTERBUTTON: u32 = 32;
    pub const HHT_ONHEADER: u32 = 2;
    pub const HHT_ONITEMSTATEICON: u32 = 4096;
    pub const HHT_ONOVERFLOW: u32 = 16384;
    pub const HHT_TOLEFT: u32 = 2048;
    pub const HHT_TORIGHT: u32 = 1024;
    pub const HDN_BEGINDRAG: u32 = 4294966986;
    pub const HDN_BEGINFILTEREDIT: u32 = 4294966982;
    pub const HDN_BEGINTRACK: u32 = 4294966970;
    pub const HDN_BEGINTRACKA: u32 = 4294966990;
    pub const HDN_BEGINTRACKW: u32 = 4294966970;
    pub const HDN_DIVIDERDBLCLICK: u32 = 4294966971;
    pub const HDN_DIVIDERDBLCLICKA: u32 = 4294966991;
    pub const HDN_DIVIDERDBLCLICKW: u32 = 4294966971;
    pub const HDN_DROPDOWN: u32 = 4294966978;
    pub const HDN_ENDDRAG: u32 = 4294966985;
    pub const HDN_ENDFILTEREDIT: u32 = 4294966981;
    pub const HDN_ENDTRACK: u32 = 4294966969;
    pub const HDN_ENDTRACKA: u32 = 4294966989;
    pub const HDN_ENDTRACKW: u32 = 4294966969;
    pub const HDN_FILTERBTNCLICK: u32 = 4294966983;
    pub const HDN_FILTERCHANGE: u32 = 4294966984;
    pub const HDN_FIRST: u32 = 4294966996;
    pub const HDN_GETDISPINFO: u32 = 4294966967;
    pub const HDN_GETDISPINFOA: u32 = 4294966987;
    pub const HDN_GETDISPINFOW: u32 = 4294966967;
    pub const HDN_ITEMCHANGED: u32 = 4294966975;
    pub const HDN_ITEMCHANGEDA: u32 = 4294966995;
    pub const HDN_ITEMCHANGEDW: u32 = 4294966975;
    pub const HDN_ITEMCHANGING: u32 = 4294966976;
    pub const HDN_ITEMCHANGINGA: u32 = 4294966996;
    pub const HDN_ITEMCHANGINGW: u32 = 4294966976;
    pub const HDN_ITEMCLICK: u32 = 4294966974;
    pub const HDN_ITEMCLICKA: u32 = 4294966994;
    pub const HDN_ITEMCLICKW: u32 = 4294966974;
    pub const HDN_ITEMDBLCLICK: u32 = 4294966973;
    pub const HDN_ITEMDBLCLICKA: u32 = 4294966993;
    pub const HDN_ITEMDBLCLICKW: u32 = 4294966973;
    pub const HDN_ITEMKEYDOWN: u32 = 4294966979;
    pub const HDN_ITEMSTATEICONCLICK: u32 = 4294966980;
    pub const HDN_LAST: u32 = 4294966897;
    pub const HDN_OVERFLOWCLICK: u32 = 4294966977;
    pub const HDN_TRACK: u32 = 4294966968;
    pub const HDN_TRACKA: u32 = 4294966988;
    pub const HDN_TRACKW: u32 = 4294966968;
    pub const HDM_CLEARFILTER: u32 = 4632;
    pub const HDM_CREATEDRAGIMAGE: u32 = 4624;
    pub const HDM_DELETEITEM: u32 = 4610;
    pub const HDM_EDITFILTER: u32 = 4631;
    pub const HDM_FIRST: u32 = 4608;
    pub const HDM_GETBITMAPMARGIN: u32 = 4629;
    pub const HDM_GETFOCUSEDITEM: u32 = 4635;
    pub const HDM_GETIMAGELIST: u32 = 4617;
    pub const HDM_GETITEM: u32 = 4619;
    pub const HDM_GETITEMA: u32 = 4611;
    pub const HDM_GETITEMCOUNT: u32 = 4608;
    pub const HDM_GETITEMDROPDOWNRECT: u32 = 4633;
    pub const HDM_GETITEMRECT: u32 = 4615;
    pub const HDM_GETITEMW: u32 = 4619;
    pub const HDM_GETORDERARRAY: u32 = 4625;
    pub const HDM_GETOVERFLOWRECT: u32 = 4634;
    pub const HDM_GETUNICODEFORMAT: u32 = 8198;
    pub const HDM_HITTEST: u32 = 4614;
    pub const HDM_INSERTITEM: u32 = 4618;
    pub const HDM_INSERTITEMA: u32 = 4609;
    pub const HDM_INSERTITEMW: u32 = 4618;
    pub const HDM_LAYOUT: u32 = 4613;
    pub const HDM_ORDERTOINDEX: u32 = 4623;
    pub const HDM_SETBITMAPMARGIN: u32 = 4628;
    pub const HDM_SETFILTERCHANGETIMEOUT: u32 = 4630;
    pub const HDM_SETFOCUSEDITEM: u32 = 4636;
    pub const HDM_SETHOTDIVIDER: u32 = 4627;
    pub const HDM_SETIMAGELIST: u32 = 4616;
    pub const HDM_SETITEM: u32 = 4620;
    pub const HDM_SETITEMA: u32 = 4612;
    pub const HDM_SETITEMW: u32 = 4620;
    pub const HDM_SETORDERARRAY: u32 = 4626;
    pub const HDM_SETUNICODEFORMAT: u32 = 8197;
    pub const TCS_BOTTOM: u32 = 2;
    pub const TCS_BUTTONS: u32 = 256;
    pub const TCS_EX_FLATSEPARATORS: u32 = 1;
    pub const TCS_EX_REGISTERDROP: u32 = 2;
    pub const TCS_FIXEDWIDTH: u32 = 1024;
    pub const TCS_FLATBUTTONS: u32 = 8;
    pub const TCS_FOCUSNEVER: u32 = 32768;
    pub const TCS_FOCUSONBUTTONDOWN: u32 = 4096;
    pub const TCS_FORCEICONLEFT: u32 = 16;
    pub const TCS_FORCELABELLEFT: u32 = 32;
    pub const TCS_HOTTRACK: u32 = 64;
    pub const TCS_MULTILINE: u32 = 512;
    pub const TCS_MULTISELECT: u32 = 4;
    pub const TCS_OWNERDRAWFIXED: u32 = 8192;
    pub const TCS_RAGGEDRIGHT: u32 = 2048;
    pub const TCS_RIGHT: u32 = 2;
    pub const TCS_RIGHTJUSTIFY: u32 = 0;
    pub const TCS_SCROLLOPPOSITE: u32 = 1;
    pub const TCS_SINGLELINE: u32 = 0;
    pub const TCS_TABS: u32 = 0;
    pub const TCS_TOOLTIPS: u32 = 16384;
    pub const TCS_VERTICAL: u32 = 128;
    pub const TCIF_IMAGE: u32 = 2;
    pub const TCIF_PARAM: u32 = 8;
    pub const TCIF_RTLREADING: u32 = 4;
    pub const TCIF_STATE: u32 = 16;
    pub const TCIF_TEXT: u32 = 1;
    pub const TCIS_BUTTONPRESSED: u32 = 1;
    pub const TCIS_HIGHLIGHTED: u32 = 2;
    pub const TCHT_NOWHERE: u32 = 1;
    pub const TCHT_ONITEM: u32 = 6;
    pub const TCHT_ONITEMICON: u32 = 2;
    pub const TCHT_ONITEMLABEL: u32 = 4;
    pub const TCN_FIRST: u32 = 4294966746;
    pub const TCN_FOCUSCHANGE: u32 = 4294966742;
    pub const TCN_GETOBJECT: u32 = 4294966743;
    pub const TCN_KEYDOWN: u32 = 4294966746;
    pub const TCN_LAST: u32 = 4294966716;
    pub const TCN_SELCHANGE: u32 = 4294966745;
    pub const TCN_SELCHANGING: u32 = 4294966744;
    pub const TCM_ADJUSTRECT: u32 = 4904;
    pub const TCM_DELETEALLITEMS: u32 = 4873;
    pub const TCM_DELETEITEM: u32 = 4872;
    pub const TCM_DESELECTALL: u32 = 4914;
    pub const TCM_FIRST: u32 = 4864;
    pub const TCM_GETCURFOCUS: u32 = 4911;
    pub const TCM_GETCURSEL: u32 = 4875;
    pub const TCM_GETEXTENDEDSTYLE: u32 = 4917;
    pub const TCM_GETIMAGELIST: u32 = 4866;
    pub const TCM_GETITEM: u32 = 4924;
    pub const TCM_GETITEMA: u32 = 4869;
    pub const TCM_GETITEMCOUNT: u32 = 4868;
    pub const TCM_GETITEMRECT: u32 = 4874;
    pub const TCM_GETITEMW: u32 = 4924;
    pub const TCM_GETROWCOUNT: u32 = 4908;
    pub const TCM_GETTOOLTIPS: u32 = 4909;
    pub const TCM_GETUNICODEFORMAT: u32 = 8198;
    pub const TCM_HIGHLIGHTITEM: u32 = 4915;
    pub const TCM_HITTEST: u32 = 4877;
    pub const TCM_INSERTITEM: u32 = 4926;
    pub const TCM_INSERTITEMA: u32 = 4871;
    pub const TCM_INSERTITEMW: u32 = 4926;
    pub const TCM_REMOVEIMAGE: u32 = 4906;
    pub const TCM_SETCURFOCUS: u32 = 4912;
    pub const TCM_SETCURSEL: u32 = 4876;
    pub const TCM_SETEXTENDEDSTYLE: u32 = 4916;
    pub const TCM_SETIMAGELIST: u32 = 4867;
    pub const TCM_SETITEM: u32 = 4925;
    pub const TCM_SETITEMA: u32 = 4870;
    pub const TCM_SETITEMEXTRA: u32 = 4878;
    pub const TCM_SETITEMSIZE: u32 = 4905;
    pub const TCM_SETITEMW: u32 = 4925;
    pub const TCM_SETMINTABWIDTH: u32 = 4913;
    pub const TCM_SETPADDING: u32 = 4907;
    pub const TCM_SETTOOLTIPS: u32 = 4910;
    pub const TCM_SETUNICODEFORMAT: u32 = 8197;
    pub const TBSTYLE_ALTDRAG: u32 = 1024;
    pub const TBSTYLE_AUTOSIZE: u32 = 16;
    pub const TBSTYLE_BUTTON: u32 = 0;
    pub const TBSTYLE_CHECK: u32 = 2;
    pub const TBSTYLE_CUSTOMERASE: u32 = 8192;
    pub const TBSTYLE_DROPDOWN: u32 = 8;
    pub const TBSTYLE_EX_DOUBLEBUFFER: u32 = 128;
    pub const TBSTYLE_EX_DRAWDDARROWS: u32 = 1;
    pub const TBSTYLE_EX_HIDECLIPPEDBUTTONS: u32 = 16;
    pub const TBSTYLE_EX_MIXEDBUTTONS: u32 = 8;
    pub const TBSTYLE_EX_MULTICOLUMN: u32 = 2;
    pub const TBSTYLE_EX_VERTICAL: u32 = 4;
    pub const TBSTYLE_FLAT: u32 = 2048;
    pub const TBSTYLE_GROUP: u32 = 4;
    pub const TBSTYLE_LIST: u32 = 4096;
    pub const TBSTYLE_NOPREFIX: u32 = 32;
    pub const TBSTYLE_REGISTERDROP: u32 = 16384;
    pub const TBSTYLE_SEP: u32 = 1;
    pub const TBSTYLE_TOOLTIPS: u32 = 256;
    pub const TBSTYLE_TRANSPARENT: u32 = 32768;
    pub const TBSTYLE_WRAPABLE: u32 = 512;
    pub const BTNS_AUTOSIZE: u32 = 16;
    pub const BTNS_BUTTON: u32 = 0;
    pub const BTNS_CHECK: u32 = 2;
    pub const BTNS_DROPDOWN: u32 = 8;
    pub const BTNS_GROUP: u32 = 4;
    pub const BTNS_NOPREFIX: u32 = 32;
    pub const BTNS_SEP: u32 = 1;
    pub const BTNS_SHOWTEXT: u32 = 64;
    pub const BTNS_WHOLEDROPDOWN: u32 = 128;
    pub const TBSTATE_CHECKED: u32 = 1;
    pub const TBSTATE_ELLIPSES: u32 = 64;
    pub const TBSTATE_ENABLED: u32 = 4;
    pub const TBSTATE_HIDDEN: u32 = 8;
    pub const TBSTATE_INDETERMINATE: u32 = 16;
    pub const TBSTATE_MARKED: u32 = 128;
    pub const TBSTATE_PRESSED: u32 = 2;
    pub const TBSTATE_WRAP: u32 = 32;
    pub const TBIF_BYINDEX: u32 = 2147483648;
    pub const TBIF_COMMAND: u32 = 32;
    pub const TBIF_IMAGE: u32 = 1;
    pub const TBIF_LPARAM: u32 = 16;
    pub const TBIF_SIZE: u32 = 64;
    pub const TBIF_STATE: u32 = 4;
    pub const TBIF_STYLE: u32 = 8;
    pub const TBIF_TEXT: u32 = 2;
    pub const TBN_BEGINADJUST: u32 = 4294966593;
    pub const TBN_BEGINDRAG: u32 = 4294966595;
    pub const TBN_CUSTHELP: u32 = 4294966587;
    pub const TBN_DELETINGBUTTON: u32 = 4294966581;
    pub const TBN_DRAGOUT: u32 = 4294966582;
    pub const TBN_DRAGOVER: u32 = 4294966569;
    pub const TBN_DROPDOWN: u32 = 4294966586;
    pub const TBN_DUPACCELERATOR: u32 = 4294966571;
    pub const TBN_ENDADJUST: u32 = 4294966592;
    pub const TBN_ENDDRAG: u32 = 4294966594;
    pub const TBN_FIRST: u32 = 4294966596;
    pub const TBN_GETBUTTONINFO: u32 = 4294966576;
    pub const TBN_GETBUTTONINFOA: u32 = 4294966596;
    pub const TBN_GETBUTTONINFOW: u32 = 4294966576;
    pub const TBN_GETDISPINFO: u32 = 4294966579;
    pub const TBN_GETDISPINFOA: u32 = 4294966580;
    pub const TBN_GETDISPINFOW: u32 = 4294966579;
    pub const TBN_GETINFOTIP: u32 = 4294966577;
    pub const TBN_GETINFOTIPA: u32 = 4294966578;
    pub const TBN_GETINFOTIPW: u32 = 4294966577;
    pub const TBN_GETOBJECT: u32 = 4294966584;
    pub const TBN_HOTITEMCHANGE: u32 = 4294966583;
    pub const TBN_INITCUSTOMIZE: u32 = 4294966573;
    pub const TBN_LAST: u32 = 4294966576;
    pub const TBN_MAPACCELERATOR: u32 = 4294966568;
    pub const TBN_QUERYDELETE: u32 = 4294966589;
    pub const TBN_QUERYINSERT: u32 = 4294966590;
    pub const TBN_RESET: u32 = 4294966591;
    pub const TBN_RESTORE: u32 = 4294966575;
    pub const TBN_SAVE: u32 = 4294966574;
    pub const TBN_TOOLBARCHANGE: u32 = 4294966588;
    pub const TBN_WRAPACCELERATOR: u32 = 4294966570;
    pub const TBN_WRAPHOTITEM: u32 = 4294966572;
    pub const TB_ADDBITMAP: u32 = 1043;
    pub const TB_ADDBUTTONS: u32 = 1092;
    pub const TB_ADDBUTTONSA: u32 = 1044;
    pub const TB_ADDBUTTONSW: u32 = 1092;
    pub const TB_ADDSTRING: u32 = 1101;
    pub const TB_ADDSTRINGA: u32 = 1052;
    pub const TB_ADDSTRINGW: u32 = 1101;
    pub const TB_AUTOSIZE: u32 = 1057;
    pub const TB_BOTTOM: u32 = 7;
    pub const TB_BUTTONCOUNT: u32 = 1048;
    pub const TB_BUTTONSTRUCTSIZE: u32 = 1054;
    pub const TB_CHANGEBITMAP: u32 = 1067;
    pub const TB_CHECKBUTTON: u32 = 1026;
    pub const TB_COMMANDTOINDEX: u32 = 1049;
    pub const TB_CUSTOMIZE: u32 = 1051;
    pub const TB_DELETEBUTTON: u32 = 1046;
    pub const TB_ENABLEBUTTON: u32 = 1025;
    pub const TB_ENDTRACK: u32 = 8;
    pub const TB_GETANCHORHIGHLIGHT: u32 = 1098;
    pub const TB_GETBITMAP: u32 = 1068;
    pub const TB_GETBITMAPFLAGS: u32 = 1065;
    pub const TB_GETBUTTON: u32 = 1047;
    pub const TB_GETBUTTONINFO: u32 = 1087;
    pub const TB_GETBUTTONINFOA: u32 = 1089;
    pub const TB_GETBUTTONINFOW: u32 = 1087;
    pub const TB_GETBUTTONSIZE: u32 = 1082;
    pub const TB_GETBUTTONTEXT: u32 = 1099;
    pub const TB_GETBUTTONTEXTA: u32 = 1069;
    pub const TB_GETBUTTONTEXTW: u32 = 1099;
    pub const TB_GETCOLORSCHEME: u32 = 8195;
    pub const TB_GETDISABLEDIMAGELIST: u32 = 1079;
    pub const TB_GETEXTENDEDSTYLE: u32 = 1109;
    pub const TB_GETHOTIMAGELIST: u32 = 1077;
    pub const TB_GETHOTITEM: u32 = 1095;
    pub const TB_GETIDEALSIZE: u32 = 1123;
    pub const TB_GETIMAGELIST: u32 = 1073;
    pub const TB_GETIMAGELISTCOUNT: u32 = 1122;
    pub const TB_GETINSERTMARK: u32 = 1103;
    pub const TB_GETINSERTMARKCOLOR: u32 = 1113;
    pub const TB_GETITEMDROPDOWNRECT: u32 = 1127;
    pub const TB_GETITEMRECT: u32 = 1053;
    pub const TB_GETMAXSIZE: u32 = 1107;
    pub const TB_GETMETRICS: u32 = 1125;
    pub const TB_GETOBJECT: u32 = 1086;
    pub const TB_GETPADDING: u32 = 1110;
    pub const TB_GETPRESSEDIMAGELIST: u32 = 1129;
    pub const TB_GETRECT: u32 = 1075;
    pub const TB_GETROWS: u32 = 1064;
    pub const TB_GETSTATE: u32 = 1042;
    pub const TB_GETSTRING: u32 = 1115;
    pub const TB_GETSTRINGA: u32 = 1116;
    pub const TB_GETSTRINGW: u32 = 1115;
    pub const TB_GETSTYLE: u32 = 1081;
    pub const TB_GETTEXTROWS: u32 = 1085;
    pub const TB_GETTOOLTIPS: u32 = 1059;
    pub const TB_GETUNICODEFORMAT: u32 = 8198;
    pub const TB_HASACCELERATOR: u32 = 1119;
    pub const TB_HIDEBUTTON: u32 = 1028;
    pub const TB_HITTEST: u32 = 1093;
    pub const TB_INDETERMINATE: u32 = 1029;
    pub const TB_INSERTBUTTON: u32 = 1091;
    pub const TB_INSERTBUTTONA: u32 = 1045;
    pub const TB_INSERTBUTTONW: u32 = 1091;
    pub const TB_INSERTMARKHITTEST: u32 = 1105;
    pub const TB_ISBUTTONCHECKED: u32 = 1034;
    pub const TB_ISBUTTONENABLED: u32 = 1033;
    pub const TB_ISBUTTONHIDDEN: u32 = 1036;
    pub const TB_ISBUTTONHIGHLIGHTED: u32 = 1038;
    pub const TB_ISBUTTONINDETERMINATE: u32 = 1037;
    pub const TB_ISBUTTONPRESSED: u32 = 1035;
    pub const TB_LINEDOWN: u32 = 1;
    pub const TB_LINEUP: u32 = 0;
    pub const TB_LOADIMAGES: u32 = 1074;
    pub const TB_MAPACCELERATOR: u32 = 1114;
    pub const TB_MAPACCELERATORA: u32 = 1102;
    pub const TB_MAPACCELERATORW: u32 = 1114;
    pub const TB_MARKBUTTON: u32 = 1030;
    pub const TB_MOVEBUTTON: u32 = 1106;
    pub const TB_PAGEDOWN: u32 = 3;
    pub const TB_PAGEUP: u32 = 2;
    pub const TB_PRESSBUTTON: u32 = 1027;
    pub const TB_REPLACEBITMAP: u32 = 1070;
    pub const TB_SAVERESTORE: u32 = 1100;
    pub const TB_SAVERESTOREA: u32 = 1050;
    pub const TB_SAVERESTOREW: u32 = 1100;
    pub const TB_SETANCHORHIGHLIGHT: u32 = 1097;
    pub const TB_SETBITMAPSIZE: u32 = 1056;
    pub const TB_SETBOUNDINGSIZE: u32 = 1117;
    pub const TB_SETBUTTONINFO: u32 = 1088;
    pub const TB_SETBUTTONINFOA: u32 = 1090;
    pub const TB_SETBUTTONINFOW: u32 = 1088;
    pub const TB_SETBUTTONSIZE: u32 = 1055;
    pub const TB_SETBUTTONWIDTH: u32 = 1083;
    pub const TB_SETCMDID: u32 = 1066;
    pub const TB_SETCOLORSCHEME: u32 = 8194;
    pub const TB_SETDISABLEDIMAGELIST: u32 = 1078;
    pub const TB_SETDRAWTEXTFLAGS: u32 = 1094;
    pub const TB_SETEXTENDEDSTYLE: u32 = 1108;
    pub const TB_SETHOTIMAGELIST: u32 = 1076;
    pub const TB_SETHOTITEM: u32 = 1096;
    pub const TB_SETHOTITEM2: u32 = 1118;
    pub const TB_SETIMAGELIST: u32 = 1072;
    pub const TB_SETINDENT: u32 = 1071;
    pub const TB_SETINSERTMARK: u32 = 1104;
    pub const TB_SETINSERTMARKCOLOR: u32 = 1112;
    pub const TB_SETLISTGAP: u32 = 1120;
    pub const TB_SETMAXTEXTROWS: u32 = 1084;
    pub const TB_SETMETRICS: u32 = 1126;
    pub const TB_SETPADDING: u32 = 1111;
    pub const TB_SETPARENT: u32 = 1061;
    pub const TB_SETPRESSEDIMAGELIST: u32 = 1128;
    pub const TB_SETROWS: u32 = 1063;
    pub const TB_SETSTATE: u32 = 1041;
    pub const TB_SETSTYLE: u32 = 1080;
    pub const TB_SETTOOLTIPS: u32 = 1060;
    pub const TB_SETUNICODEFORMAT: u32 = 8197;
    pub const TB_SETWINDOWTHEME: u32 = 8203;
    pub const TB_THUMBPOSITION: u32 = 4;
    pub const TB_THUMBTRACK: u32 = 5;
    pub const TB_TOP: u32 = 6;
    pub const TBIMHT_AFTER: u32 = 1;
    pub const TBIMHT_BACKGROUND: u32 = 2;
    pub const TBIMHT_NONE: u32 = 0;
    pub const TBDDRET_DEFAULT: u32 = 0;
    pub const TBDDRET_NODEFAULT: u32 = 1;
    pub const TBDDRET_TREATPRESSED: u32 = 2;
    pub const TBMF_BARPAD: u32 = 2;
    pub const TBMF_BUTTONSPACING: u32 = 4;
    pub const TBMF_PAD: u32 = 1;
    pub const HICF_ACCELERATOR: u32 = 4;
    pub const HICF_ARROWKEYS: u32 = 2;
    pub const HICF_DUPACCEL: u32 = 8;
    pub const HICF_ENTERING: u32 = 16;
    pub const HICF_LEAVING: u32 = 32;
    pub const HICF_LMOUSE: u32 = 128;
    pub const HICF_MOUSE: u32 = 1;
    pub const HICF_OTHER: u32 = 0;
    pub const HICF_RESELECT: u32 = 64;
    pub const HICF_TOGGLEDROPDOWN: u32 = 256;
    pub const NM_CHAR: u32 = 4294967278;
    pub const NM_CLICK: u32 = 4294967294;
    pub const NM_CUSTOMDRAW: u32 = 4294967284;
    pub const NM_CUSTOMTEXT: u32 = 4294967272;
    pub const NM_DBLCLK: u32 = 4294967293;
    pub const NM_FIRST: u32 = 0;
    pub const NM_FONTCHANGED: u32 = 4294967273;
    pub const NM_GETCUSTOMSPLITRECT: u32 = 4294966049;
    pub const NM_HOVER: u32 = 4294967283;
    pub const NM_KEYDOWN: u32 = 4294967281;
    pub const NM_KILLFOCUS: u32 = 4294967288;
    pub const NM_LAST: u32 = 4294967197;
    pub const NM_LDOWN: u32 = 4294967276;
    pub const NM_NCHITTEST: u32 = 4294967282;
    pub const NM_OUTOFMEMORY: u32 = 4294967295;
    pub const NM_RCLICK: u32 = 4294967291;
    pub const NM_RDBLCLK: u32 = 4294967290;
    pub const NM_RDOWN: u32 = 4294967275;
    pub const NM_RELEASEDCAPTURE: u32 = 4294967280;
    pub const NM_RETURN: u32 = 4294967292;
    pub const NM_SETCURSOR: u32 = 4294967279;
    pub const NM_SETFOCUS: u32 = 4294967289;
    pub const NM_THEMECHANGED: u32 = 4294967274;
    pub const NM_TOOLTIPSCREATED: u32 = 4294967277;
    pub const NM_TVSTATEIMAGECHANGING: u32 = 4294967272;
    pub const CDDS_ITEM: u32 = 65536;
    pub const CDDS_ITEMPOSTERASE: u32 = 65540;
    pub const CDDS_ITEMPOSTPAINT: u32 = 65538;
    pub const CDDS_ITEMPREERASE: u32 = 65539;
    pub const CDDS_ITEMPREPAINT: u32 = 65537;
    pub const CDDS_POSTERASE: u32 = 4;
    pub const CDDS_POSTPAINT: u32 = 2;
    pub const CDDS_PREERASE: u32 = 3;
    pub const CDDS_PREPAINT: u32 = 1;
    pub const CDDS_SUBITEM: u32 = 131072;
    pub const CDRF_DODEFAULT: u32 = 0;
    pub const CDRF_DOERASE: u32 = 8;
    pub const CDRF_NEWFONT: u32 = 2;
    pub const CDRF_NOTIFYITEMDRAW: u32 = 32;
    pub const CDRF_NOTIFYPOSTERASE: u32 = 64;
    pub const CDRF_NOTIFYPOSTPAINT: u32 = 16;
    pub const CDRF_NOTIFYSUBITEMDRAW: u32 = 32;
    pub const CDRF_SKIPDEFAULT: u32 = 4;
    pub const CDRF_SKIPPOSTPAINT: u32 = 256;
    pub const CDIS_CHECKED: u32 = 8;
    pub const CDIS_DEFAULT: u32 = 32;
    pub const CDIS_DISABLED: u32 = 4;
    pub const CDIS_DROPHILITED: u32 = 4096;
    pub const CDIS_FOCUS: u32 = 16;
    pub const CDIS_GRAYED: u32 = 2;
    pub const CDIS_HOT: u32 = 64;
    pub const CDIS_INDETERMINATE: u32 = 256;
    pub const CDIS_MARKED: u32 = 128;
    pub const CDIS_NEARHOT: u32 = 1024;
    pub const CDIS_OTHERSIDEHOT: u32 = 2048;
    pub const CDIS_SELECTED: u32 = 1;
    pub const CDIS_SHOWKEYBOARDCUES: u32 = 512;
    pub const CCS_ADJUSTABLE: u32 = 32;
    pub const CCS_BOTTOM: u32 = 3;
    pub const CCS_NODIVIDER: u32 = 64;
    pub const CCS_NOMOVEY: u32 = 2;
    pub const CCS_NOPARENTALIGN: u32 = 8;
    pub const CCS_NORESIZE: u32 = 4;
    pub const CCS_TOP: u32 = 1;
    pub const CCS_VERT: u32 = 128;
    pub const IDB_HIST_DISABLED: u32 = 14;
    pub const IDB_HIST_HOT: u32 = 13;
    pub const IDB_HIST_LARGE_COLOR: u32 = 9;
    pub const IDB_HIST_NORMAL: u32 = 12;
    pub const IDB_HIST_PRESSED: u32 = 15;
    pub const IDB_HIST_SMALL_COLOR: u32 = 8;
    pub const IDB_STD_LARGE_COLOR: u32 = 1;
    pub const IDB_STD_SMALL_COLOR: u32 = 0;
    pub const IDB_VIEW_LARGE_COLOR: u32 = 5;
    pub const IDB_VIEW_SMALL_COLOR: u32 = 4;
    pub const STD_COPY: u32 = 1;
    pub const STD_CUT: u32 = 0;
    pub const STD_DELETE: u32 = 5;
    pub const STD_FILENEW: u32 = 6;
    pub const STD_FILEOPEN: u32 = 7;
    pub const STD_FILESAVE: u32 = 8;
    pub const STD_FIND: u32 = 12;
    pub const STD_HELP: u32 = 11;
    pub const STD_PASTE: u32 = 2;
    pub const STD_PRINT: u32 = 14;
    pub const STD_PRINTPRE: u32 = 9;
    pub const STD_PROPERTIES: u32 = 10;
    pub const STD_REDOW: u32 = 4;
    pub const STD_REPLACE: u32 = 13;
    pub const STD_UNDO: u32 = 3;
    pub const VIEW_DETAILS: u32 = 3;
    pub const VIEW_LARGEICONS: u32 = 0;
    pub const VIEW_LIST: u32 = 2;
    pub const VIEW_NETCONNECT: u32 = 9;
    pub const VIEW_NETDISCONNECT: u32 = 10;
    pub const VIEW_NEWFOLDER: u32 = 11;
    pub const VIEW_PARENTFOLDER: u32 = 8;
    pub const VIEW_SMALLICONS: u32 = 1;
    pub const VIEW_SORTDATE: u32 = 6;
    pub const VIEW_SORTNAME: u32 = 4;
    pub const VIEW_SORTSIZE: u32 = 5;
    pub const VIEW_SORTTYPE: u32 = 7;
    pub const VIEW_VIEWMENU: u32 = 12;
    pub const HIST_ADDTOFAVORITES: u32 = 3;
    pub const HIST_BACK: u32 = 0;
    pub const HIST_FAVORITES: u32 = 2;
    pub const HIST_FORWARD: u32 = 1;
    pub const HIST_VIEWTREE: u32 = 4;
    pub const TTN_FIRST: u32 = 4294966776;
    pub const TTN_GETDISPINFO: u32 = 4294966766;
    pub const TTN_GETDISPINFOA: u32 = 4294966776;
    pub const TTN_GETDISPINFOW: u32 = 4294966766;
    pub const TTN_LAST: u32 = 4294966747;
    pub const TTN_LINKCLICK: u32 = 4294966773;
    pub const TTN_NEEDTEXT: u32 = 4294966766;
    pub const TTN_NEEDTEXTA: u32 = 4294966776;
    pub const TTN_NEEDTEXTW: u32 = 4294966766;
    pub const TTN_POP: u32 = 4294966774;
    pub const TTN_SHOW: u32 = 4294966775;
    pub const TTM_ACTIVATE: u32 = 1025;
    pub const TTM_ADDTOOL: u32 = 1074;
    pub const TTM_ADDTOOLA: u32 = 1028;
    pub const TTM_ADDTOOLW: u32 = 1074;
    pub const TTM_ADJUSTRECT: u32 = 1055;
    pub const TTM_DELTOOL: u32 = 1075;
    pub const TTM_DELTOOLA: u32 = 1029;
    pub const TTM_DELTOOLW: u32 = 1075;
    pub const TTM_ENUMTOOLS: u32 = 1082;
    pub const TTM_ENUMTOOLSA: u32 = 1038;
    pub const TTM_ENUMTOOLSW: u32 = 1082;
    pub const TTM_GETBUBBLESIZE: u32 = 1054;
    pub const TTM_GETCURRENTTOOL: u32 = 1083;
    pub const TTM_GETCURRENTTOOLA: u32 = 1039;
    pub const TTM_GETCURRENTTOOLW: u32 = 1083;
    pub const TTM_GETDELAYTIME: u32 = 1045;
    pub const TTM_GETMARGIN: u32 = 1051;
    pub const TTM_GETMAXTIPWIDTH: u32 = 1049;
    pub const TTM_GETTEXT: u32 = 1080;
    pub const TTM_GETTEXTA: u32 = 1035;
    pub const TTM_GETTEXTW: u32 = 1080;
    pub const TTM_GETTIPBKCOLOR: u32 = 1046;
    pub const TTM_GETTIPTEXTCOLOR: u32 = 1047;
    pub const TTM_GETTITLE: u32 = 1059;
    pub const TTM_GETTOOLCOUNT: u32 = 1037;
    pub const TTM_GETTOOLINFO: u32 = 1077;
    pub const TTM_GETTOOLINFOA: u32 = 1032;
    pub const TTM_GETTOOLINFOW: u32 = 1077;
    pub const TTM_HITTEST: u32 = 1079;
    pub const TTM_HITTESTA: u32 = 1034;
    pub const TTM_HITTESTW: u32 = 1079;
    pub const TTM_NEWTOOLRECT: u32 = 1076;
    pub const TTM_NEWTOOLRECTA: u32 = 1030;
    pub const TTM_NEWTOOLRECTW: u32 = 1076;
    pub const TTM_POP: u32 = 1052;
    pub const TTM_POPUP: u32 = 1058;
    pub const TTM_RELAYEVENT: u32 = 1031;
    pub const TTM_SETDELAYTIME: u32 = 1027;
    pub const TTM_SETMARGIN: u32 = 1050;
    pub const TTM_SETMAXTIPWIDTH: u32 = 1048;
    pub const TTM_SETTIPBKCOLOR: u32 = 1043;
    pub const TTM_SETTIPTEXTCOLOR: u32 = 1044;
    pub const TTM_SETTITLE: u32 = 1057;
    pub const TTM_SETTITLEA: u32 = 1056;
    pub const TTM_SETTITLEW: u32 = 1057;
    pub const TTM_SETTOOLINFO: u32 = 1078;
    pub const TTM_SETTOOLINFOA: u32 = 1033;
    pub const TTM_SETTOOLINFOW: u32 = 1078;
    pub const TTM_SETWINDOWTHEME: u32 = 8203;
    pub const TTM_TRACKACTIVATE: u32 = 1041;
    pub const TTM_TRACKPOSITION: u32 = 1042;
    pub const TTM_UPDATE: u32 = 1053;
    pub const TTM_UPDATETIPTEXT: u32 = 1081;
    pub const TTM_UPDATETIPTEXTA: u32 = 1036;
    pub const TTM_UPDATETIPTEXTW: u32 = 1081;
    pub const TTM_WINDOWFROMPOINT: u32 = 1040;
    pub const TTF_ABSOLUTE: u32 = 128;
    pub const TTF_CENTERTIP: u32 = 2;
    pub const TTF_DI_SETITEM: u32 = 32768;
    pub const TTF_IDISHWND: u32 = 1;
    pub const TTF_PARSELINKS: u32 = 4096;
    pub const TTF_RTLREADING: u32 = 4;
    pub const TTF_SUBCLASS: u32 = 16;
    pub const TTF_TRACK: u32 = 32;
    pub const TTF_TRANSPARENT: u32 = 256;
    pub const I_CHILDRENAUTO: u32 = 4294967294;
    pub const I_CHILDRENCALLBACK: u32 = 4294967295;
    pub const I_GROUPIDCALLBACK: u32 = 4294967295;
    pub const I_GROUPIDNONE: u32 = 4294967294;
    pub const I_IMAGECALLBACK: u32 = 4294967295;
    pub const I_IMAGENONE: u32 = 4294967294;
    pub const I_INDENTCALLBACK: u32 = 4294967295;
    pub const I_ONE_OR_MORE: u32 = 1;
    pub const I_ZERO: u32 = 0;
    pub const TBS_AUTOTICKS: u32 = 1;
    pub const TBS_BOTH: u32 = 8;
    pub const TBS_BOTTOM: u32 = 0;
    pub const TBS_DOWNISLEFT: u32 = 1024;
    pub const TBS_ENABLESELRANGE: u32 = 32;
    pub const TBS_FIXEDLENGTH: u32 = 64;
    pub const TBS_HORZ: u32 = 0;
    pub const TBS_LEFT: u32 = 4;
    pub const TBS_NOTHUMB: u32 = 128;
    pub const TBS_NOTICKS: u32 = 16;
    pub const TBS_NOTIFYBEFOREMOVE: u32 = 2048;
    pub const TBS_REVERSED: u32 = 512;
    pub const TBS_RIGHT: u32 = 0;
    pub const TBS_TOOLTIPS: u32 = 256;
    pub const TBS_TOP: u32 = 4;
    pub const TBS_TRANSPARENTBKGND: u32 = 4096;
    pub const TBS_VERT: u32 = 2;
    pub const TBM_CLEARSEL: u32 = 1043;
    pub const TBM_CLEARTICS: u32 = 1033;
    pub const TBM_GETBUDDY: u32 = 1057;
    pub const TBM_GETCHANNELRECT: u32 = 1050;
    pub const TBM_GETLINESIZE: u32 = 1048;
    pub const TBM_GETNUMTICS: u32 = 1040;
    pub const TBM_GETPAGESIZE: u32 = 1046;
    pub const TBM_GETPTICS: u32 = 1038;
    pub const TBM_GETRANGEMAX: u32 = 1026;
    pub const TBM_GETRANGEMIN: u32 = 1025;
    pub const TBM_GETSELEND: u32 = 1042;
    pub const TBM_GETSELSTART: u32 = 1041;
    pub const TBM_GETTHUMBLENGTH: u32 = 1052;
    pub const TBM_GETTHUMBRECT: u32 = 1049;
    pub const TBM_GETTIC: u32 = 1027;
    pub const TBM_GETTICPOS: u32 = 1039;
    pub const TBM_GETTOOLTIPS: u32 = 1054;
    pub const TBM_GETUNICODEFORMAT: u32 = 8198;
    pub const TBM_SETBUDDY: u32 = 1056;
    pub const TBM_SETLINESIZE: u32 = 1047;
    pub const TBM_SETPAGESIZE: u32 = 1045;
    pub const TBM_SETPOS: u32 = 1029;
    pub const TBM_SETPOSNOTIFY: u32 = 1058;
    pub const TBM_SETRANGE: u32 = 1030;
    pub const TBM_SETRANGEMAX: u32 = 1032;
    pub const TBM_SETRANGEMIN: u32 = 1031;
    pub const TBM_SETSEL: u32 = 1034;
    pub const TBM_SETSELEND: u32 = 1036;
    pub const TBM_SETSELSTART: u32 = 1035;
    pub const TBM_SETTHUMBLENGTH: u32 = 1051;
    pub const TBM_SETTIC: u32 = 1028;
    pub const TBM_SETTICFREQ: u32 = 1044;
    pub const TBM_SETTIPSIDE: u32 = 1055;
    pub const TBM_SETTOOLTIPS: u32 = 1053;
    pub const TBM_SETUNICODEFORMAT: u32 = 8197;
    pub const TBCD_CHANNEL: u32 = 3;
    pub const TBCD_THUMB: u32 = 2;
    pub const TBCD_TICS: u32 = 1;
    pub const TRBN_FIRST: u32 = 4294965795;
    pub const TRBN_LAST: u32 = 4294965777;
    pub const TRBN_THUMBPOSCHANGING: u32 = 4294965794;
    pub const UDS_ALIGNLEFT: u32 = 8;
    pub const UDS_ALIGNRIGHT: u32 = 4;
    pub const UDS_ARROWKEYS: u32 = 32;
    pub const UDS_AUTOBUDDY: u32 = 16;
    pub const UDS_HORZ: u32 = 64;
    pub const UDS_HOTTRACK: u32 = 256;
    pub const UDS_NOTHOUSANDS: u32 = 128;
    pub const UDS_SETBUDDYINT: u32 = 2;
    pub const UDS_WRAP: u32 = 1;
    pub const UDM_GETACCEL: u32 = 1132;
    pub const UDM_GETBASE: u32 = 1134;
    pub const UDM_GETBUDDY: u32 = 1130;
    pub const UDM_GETPOS: u32 = 1128;
    pub const UDM_GETPOS32: u32 = 1138;
    pub const UDM_GETRANGE: u32 = 1126;
    pub const UDM_GETRANGE32: u32 = 1136;
    pub const UDM_GETUNICODEFORMAT: u32 = 8198;
    pub const UDM_SETACCEL: u32 = 1131;
    pub const UDM_SETBASE: u32 = 1133;
    pub const UDM_SETBUDDY: u32 = 1129;
    pub const UDM_SETPOS: u32 = 1127;
    pub const UDM_SETPOS32: u32 = 1137;
    pub const UDM_SETRANGE: u32 = 1125;
    pub const UDM_SETRANGE32: u32 = 1135;
    pub const UDM_SETUNICODEFORMAT: u32 = 8197;
    pub const UDN_DELTAPOS: u32 = 4294966574;
    pub const UDN_FIRST: u32 = 4294966575;
    pub const UDN_LAST: u32 = 4294966567;
    pub const RBS_AUTOSIZE: u32 = 8192;
    pub const RBS_BANDBORDERS: u32 = 1024;
    pub const RBS_CHECKEDDISABLED: u32 = 8;
    pub const RBS_CHECKEDHOT: u32 = 6;
    pub const RBS_CHECKEDNORMAL: u32 = 5;
    pub const RBS_CHECKEDPRESSED: u32 = 7;
    pub const RBS_DBLCLKTOGGLE: u32 = 32768;
    pub const RBS_DISABLED: u32 = 4;
    pub const RBS_FIXEDORDER: u32 = 2048;
    pub const RBS_HOT: u32 = 2;
    pub const RBS_NORMAL: u32 = 1;
    pub const RBS_PUSHED: u32 = 3;
    pub const RBS_REGISTERDROP: u32 = 4096;
    pub const RBS_TOOLTIPS: u32 = 256;
    pub const RBS_UNCHECKEDDISABLED: u32 = 4;
    pub const RBS_UNCHECKEDHOT: u32 = 2;
    pub const RBS_UNCHECKEDNORMAL: u32 = 1;
    pub const RBS_UNCHECKEDPRESSED: u32 = 3;
    pub const RBS_VARHEIGHT: u32 = 512;
    pub const RBS_VERTICALGRIPPER: u32 = 16384;
    pub const RBBIM_BACKGROUND: u32 = 128;
    pub const RBBIM_CHEVRONLOCATION: u32 = 4096;
    pub const RBBIM_CHEVRONSTATE: u32 = 8192;
    pub const RBBIM_CHILD: u32 = 16;
    pub const RBBIM_CHILDSIZE: u32 = 32;
    pub const RBBIM_COLORS: u32 = 2;
    pub const RBBIM_HEADERSIZE: u32 = 2048;
    pub const RBBIM_ID: u32 = 256;
    pub const RBBIM_IDEALSIZE: u32 = 512;
    pub const RBBIM_IMAGE: u32 = 8;
    pub const RBBIM_LPARAM: u32 = 1024;
    pub const RBBIM_SIZE: u32 = 64;
    pub const RBBIM_STYLE: u32 = 1;
    pub const RBBIM_TEXT: u32 = 4;
    pub const RBBS_BREAK: u32 = 1;
    pub const RBBS_CHILDEDGE: u32 = 4;
    pub const RBBS_FIXEDBMP: u32 = 32;
    pub const RBBS_FIXEDSIZE: u32 = 2;
    pub const RBBS_GRIPPERALWAYS: u32 = 128;
    pub const RBBS_HIDDEN: u32 = 8;
    pub const RBBS_HIDETITLE: u32 = 1024;
    pub const RBBS_NOGRIPPER: u32 = 256;
    pub const RBBS_NOVERT: u32 = 16;
    pub const RBBS_TOPALIGN: u32 = 2048;
    pub const RBBS_USECHEVRON: u32 = 512;
    pub const RBBS_VARIABLEHEIGHT: u32 = 64;
    pub const RBHT_CAPTION: u32 = 2;
    pub const RBHT_CHEVRON: u32 = 8;
    pub const RBHT_CLIENT: u32 = 3;
    pub const RBHT_GRABBER: u32 = 4;
    pub const RBHT_NOWHERE: u32 = 1;
    pub const RBHT_SPLITTER: u32 = 16;
    pub const RBN_AUTOBREAK: u32 = 4294966443;
    pub const RBN_AUTOSIZE: u32 = 4294966462;
    pub const RBN_BEGINDRAG: u32 = 4294966461;
    pub const RBN_CHEVRONPUSHED: u32 = 4294966455;
    pub const RBN_CHILDSIZE: u32 = 4294966457;
    pub const RBN_DELETEDBAND: u32 = 4294966458;
    pub const RBN_DELETINGBAND: u32 = 4294966459;
    pub const RBN_ENDDRAG: u32 = 4294966460;
    pub const RBN_FIRST: u32 = 4294966465;
    pub const RBN_GETOBJECT: u32 = 4294966464;
    pub const RBN_HEIGHTCHANGE: u32 = 4294966465;
    pub const RBN_LAST: u32 = 4294966437;
    pub const RBN_LAYOUTCHANGED: u32 = 4294966463;
    pub const RBN_MINMAX: u32 = 4294966444;
    pub const RBN_SPLITTERDRAG: u32 = 4294966454;
    pub const RBIM_IMAGELIST: u32 = 1;
    pub const RBAB_ADDBAND: u32 = 2;
    pub const RBAB_AUTOSIZE: u32 = 1;
    pub const RB_BEGINDRAG: u32 = 1048;
    pub const RB_DELETEBAND: u32 = 1026;
    pub const RB_DRAGMOVE: u32 = 1050;
    pub const RB_ENDDRAG: u32 = 1049;
    pub const RB_GETBANDBORDERS: u32 = 1058;
    pub const RB_GETBANDCOUNT: u32 = 1036;
    pub const RB_GETBANDINFO: u32 = 1052;
    pub const RB_GETBANDINFOA: u32 = 1053;
    pub const RB_GETBANDINFOW: u32 = 1052;
    pub const RB_GETBANDMARGINS: u32 = 1064;
    pub const RB_GETBARHEIGHT: u32 = 1051;
    pub const RB_GETBARINFO: u32 = 1027;
    pub const RB_GETBKCOLOR: u32 = 1044;
    pub const RB_GETCOLORSCHEME: u32 = 8195;
    pub const RB_GETDROPTARGET: u32 = 8196;
    pub const RB_GETEXTENDEDSTYLE: u32 = 1066;
    pub const RB_GETPALETTE: u32 = 1062;
    pub const RB_GETRECT: u32 = 1033;
    pub const RB_GETROWCOUNT: u32 = 1037;
    pub const RB_GETROWHEIGHT: u32 = 1038;
    pub const RB_GETTEXTCOLOR: u32 = 1046;
    pub const RB_GETTOOLTIPS: u32 = 1041;
    pub const RB_GETUNICODEFORMAT: u32 = 8198;
    pub const RB_HITTEST: u32 = 1032;
    pub const RB_IDTOINDEX: u32 = 1040;
    pub const RB_INSERTBAND: u32 = 1034;
    pub const RB_INSERTBANDA: u32 = 1025;
    pub const RB_INSERTBANDW: u32 = 1034;
    pub const RB_MAXIMIZEBAND: u32 = 1055;
    pub const RB_MINIMIZEBAND: u32 = 1054;
    pub const RB_MOVEBAND: u32 = 1063;
    pub const RB_PUSHCHEVRON: u32 = 1067;
    pub const RB_SETBANDINFO: u32 = 1035;
    pub const RB_SETBANDINFOA: u32 = 1030;
    pub const RB_SETBANDINFOW: u32 = 1035;
    pub const RB_SETBANDWIDTH: u32 = 1068;
    pub const RB_SETBARINFO: u32 = 1028;
    pub const RB_SETBKCOLOR: u32 = 1043;
    pub const RB_SETCOLORSCHEME: u32 = 8194;
    pub const RB_SETEXTENDEDSTYLE: u32 = 1065;
    pub const RB_SETPALETTE: u32 = 1061;
    pub const RB_SETPARENT: u32 = 1031;
    pub const RB_SETTEXTCOLOR: u32 = 1045;
    pub const RB_SETTOOLTIPS: u32 = 1042;
    pub const RB_SETUNICODEFORMAT: u32 = 8197;
    pub const RB_SETWINDOWTHEME: u32 = 8203;
    pub const RB_SHOWBAND: u32 = 1059;
    pub const RB_SIZETORECT: u32 = 1047;
    pub const MCM_FIRST: u32 = 4096;
    pub const MCM_GETCALENDARBORDER: u32 = 4127;
    pub const MCM_GETCALENDARCOUNT: u32 = 4119;
    pub const MCM_GETCALENDARGRIDINFO: u32 = 4120;
    pub const MCM_GETCALID: u32 = 4123;
    pub const MCM_GETCOLOR: u32 = 4107;
    pub const MCM_GETCURRENTVIEW: u32 = 4118;
    pub const MCM_GETCURSEL: u32 = 4097;
    pub const MCM_GETFIRSTDAYOFWEEK: u32 = 4112;
    pub const MCM_GETMAXSELCOUNT: u32 = 4099;
    pub const MCM_GETMAXTODAYWIDTH: u32 = 4117;
    pub const MCM_GETMINREQRECT: u32 = 4105;
    pub const MCM_GETMONTHDELTA: u32 = 4115;
    pub const MCM_GETMONTHRANGE: u32 = 4103;
    pub const MCM_GETRANGE: u32 = 4113;
    pub const MCM_GETSELRANGE: u32 = 4101;
    pub const MCM_GETTODAY: u32 = 4109;
    pub const MCM_GETUNICODEFORMAT: u32 = 8198;
    pub const MCM_HITTEST: u32 = 4110;
    pub const MCM_SETCALENDARBORDER: u32 = 4126;
    pub const MCM_SETCALID: u32 = 4124;
    pub const MCM_SETCOLOR: u32 = 4106;
    pub const MCM_SETCURRENTVIEW: u32 = 4128;
    pub const MCM_SETCURSEL: u32 = 4098;
    pub const MCM_SETDAYSTATE: u32 = 4104;
    pub const MCM_SETFIRSTDAYOFWEEK: u32 = 4111;
    pub const MCM_SETMAXSELCOUNT: u32 = 4100;
    pub const MCM_SETMONTHDELTA: u32 = 4116;
    pub const MCM_SETRANGE: u32 = 4114;
    pub const MCM_SETSELRANGE: u32 = 4102;
    pub const MCM_SETTODAY: u32 = 4108;
    pub const MCM_SETUNICODEFORMAT: u32 = 8197;
    pub const MCM_SIZERECTTOMIN: u32 = 4125;
    pub const MCN_FIRST: u32 = 4294966550;
    pub const MCN_GETDAYSTATE: u32 = 4294966549;
    pub const MCN_LAST: u32 = 4294966544;
    pub const MCN_SELCHANGE: u32 = 4294966547;
    pub const MCN_SELECT: u32 = 4294966550;
    pub const MCN_VIEWCHANGE: u32 = 4294966546;
    pub const MCS_DAYSTATE: u32 = 1;
    pub const MCS_MULTISELECT: u32 = 2;
    pub const MCS_NOSELCHANGEONNAV: u32 = 256;
    pub const MCS_NOTODAY: u32 = 16;
    pub const MCS_NOTODAYCIRCLE: u32 = 8;
    pub const MCS_NOTRAILINGDATES: u32 = 64;
    pub const MCS_SHORTDAYSOFWEEK: u32 = 128;
    pub const MCS_WEEKNUMBERS: u32 = 4;
    pub const MCHT_CALENDAR: u32 = 131072;
    pub const MCHT_CALENDARBK: u32 = 131072;
    pub const MCHT_CALENDARCONTROL: u32 = 1048576;
    pub const MCHT_CALENDARDATE: u32 = 131073;
    pub const MCHT_CALENDARDATEMAX: u32 = 131077;
    pub const MCHT_CALENDARDATEMIN: u32 = 131076;
    pub const MCHT_CALENDARDATENEXT: u32 = 16908289;
    pub const MCHT_CALENDARDATEPREV: u32 = 33685505;
    pub const MCHT_CALENDARDAY: u32 = 131074;
    pub const MCHT_CALENDARWEEKNUM: u32 = 131075;
    pub const MCHT_NEXT: u32 = 16777216;
    pub const MCHT_NOWHERE: u32 = 0;
    pub const MCHT_PREV: u32 = 33554432;
    pub const MCHT_TITLE: u32 = 65536;
    pub const MCHT_TITLEBK: u32 = 65536;
    pub const MCHT_TITLEBTNNEXT: u32 = 16842755;
    pub const MCHT_TITLEBTNPREV: u32 = 33619971;
    pub const MCHT_TITLEMONTH: u32 = 65537;
    pub const MCHT_TITLEYEAR: u32 = 65538;
    pub const MCHT_TODAYLINK: u32 = 196608;
    pub const MCSC_BACKGROUND: u32 = 0;
    pub const MCSC_MONTHBK: u32 = 4;
    pub const MCSC_TEXT: u32 = 1;
    pub const MCSC_TITLEBK: u32 = 2;
    pub const MCSC_TITLETEXT: u32 = 3;
    pub const MCSC_TRAILINGTEXT: u32 = 5;
    pub const MCMV_CENTURY: u32 = 3;
    pub const MCMV_DECADE: u32 = 2;
    pub const MCMV_MAX: u32 = 3;
    pub const MCMV_MONTH: u32 = 0;
    pub const MCMV_YEAR: u32 = 1;
    pub const MCGIF_DATE: u32 = 1;
    pub const MCGIF_NAME: u32 = 4;
    pub const MCGIF_RECT: u32 = 2;
    pub const MCGIP_CALENDAR: u32 = 4;
    pub const MCGIP_CALENDARBODY: u32 = 6;
    pub const MCGIP_CALENDARCELL: u32 = 8;
    pub const MCGIP_CALENDARCONTROL: u32 = 0;
    pub const MCGIP_CALENDARHEADER: u32 = 5;
    pub const MCGIP_CALENDARROW: u32 = 7;
    pub const MCGIP_FOOTER: u32 = 3;
    pub const MCGIP_NEXT: u32 = 1;
    pub const MCGIP_PREV: u32 = 2;
    pub const DTM_CLOSEMONTHCAL: u32 = 4109;
    pub const DTM_FIRST: u32 = 4096;
    pub const DTM_GETDATETIMEPICKERINFO: u32 = 4110;
    pub const DTM_GETIDEALSIZE: u32 = 4111;
    pub const DTM_GETMCCOLOR: u32 = 4103;
    pub const DTM_GETMCFONT: u32 = 4106;
    pub const DTM_GETMCSTYLE: u32 = 4108;
    pub const DTM_GETMONTHCAL: u32 = 4104;
    pub const DTM_GETRANGE: u32 = 4099;
    pub const DTM_GETSYSTEMTIME: u32 = 4097;
    pub const DTM_SETFORMAT: u32 = 4146;
    pub const DTM_SETFORMATA: u32 = 4101;
    pub const DTM_SETFORMATW: u32 = 4146;
    pub const DTM_SETMCCOLOR: u32 = 4102;
    pub const DTM_SETMCFONT: u32 = 4105;
    pub const DTM_SETMCSTYLE: u32 = 4107;
    pub const DTM_SETRANGE: u32 = 4100;
    pub const DTM_SETSYSTEMTIME: u32 = 4098;
    pub const DTN_CLOSEUP: u32 = 4294966543;
    pub const DTN_DATETIMECHANGE: u32 = 4294966537;
    pub const DTN_DROPDOWN: u32 = 4294966542;
    pub const DTN_FIRST: u32 = 4294966556;
    pub const DTN_FIRST2: u32 = 4294966543;
    pub const DTN_FORMAT: u32 = 4294966553;
    pub const DTN_FORMATA: u32 = 4294966540;
    pub const DTN_FORMATQUERY: u32 = 4294966554;
    pub const DTN_FORMATQUERYA: u32 = 4294966541;
    pub const DTN_FORMATQUERYW: u32 = 4294966554;
    pub const DTN_FORMATW: u32 = 4294966553;
    pub const DTN_LAST: u32 = 4294966551;
    pub const DTN_LAST2: u32 = 4294966497;
    pub const DTN_USERSTRING: u32 = 4294966551;
    pub const DTN_USERSTRINGA: u32 = 4294966538;
    pub const DTN_USERSTRINGW: u32 = 4294966551;
    pub const DTN_WMKEYDOWN: u32 = 4294966552;
    pub const DTN_WMKEYDOWNA: u32 = 4294966539;
    pub const DTN_WMKEYDOWNW: u32 = 4294966552;
    pub const DTS_APPCANPARSE: u32 = 16;
    pub const DTS_LONGDATEFORMAT: u32 = 4;
    pub const DTS_RIGHTALIGN: u32 = 32;
    pub const DTS_SHORTDATECENTURYFORMAT: u32 = 12;
    pub const DTS_SHORTDATEFORMAT: u32 = 0;
    pub const DTS_SHOWNONE: u32 = 2;
    pub const DTS_TIMEFORMAT: u32 = 9;
    pub const DTS_UPDOWN: u32 = 1;
    pub const GDT_ERROR: u32 = 4294967295;
    pub const GDT_NONE: u32 = 1;
    pub const GDT_VALID: u32 = 0;
    pub const HKM_GETHOTKEY: u32 = 1026;
    pub const HKM_SETHOTKEY: u32 = 1025;
    pub const HKM_SETRULES: u32 = 1027;
    pub const HKCOMB_A: u32 = 8;
    pub const HKCOMB_C: u32 = 4;
    pub const HKCOMB_CA: u32 = 64;
    pub const HKCOMB_NONE: u32 = 1;
    pub const HKCOMB_S: u32 = 2;
    pub const HKCOMB_SA: u32 = 32;
    pub const HKCOMB_SC: u32 = 16;
    pub const HKCOMB_SCA: u32 = 128;
    pub const HOTKEYF_ALT: u32 = 4;
    pub const HOTKEYF_CONTROL: u32 = 2;
    pub const HOTKEYF_EXT: u32 = 8;
    pub const HOTKEYF_SHIFT: u32 = 1;
    pub const IPM_CLEARADDRESS: u32 = 1124;
    pub const IPM_GETADDRESS: u32 = 1126;
    pub const IPM_ISBLANK: u32 = 1129;
    pub const IPM_SETADDRESS: u32 = 1125;
    pub const IPM_SETFOCUS: u32 = 1128;
    pub const IPM_SETRANGE: u32 = 1127;
    pub const IPN_FIELDCHANGED: u32 = 4294966436;
    pub const IPN_FIRST: u32 = 4294966436;
    pub const IPN_LAST: u32 = 4294966417;
    pub const TDF_ALLOW_DIALOG_CANCELLATION: u32 = 8;
    pub const TDF_CALLBACK_TIMER: u32 = 2048;
    pub const TDF_CAN_BE_MINIMIZED: u32 = 32768;
    pub const TDF_ENABLE_HYPERLINKS: u32 = 1;
    pub const TDF_EXPANDED_BY_DEFAULT: u32 = 128;
    pub const TDF_EXPAND_FOOTER_AREA: u32 = 64;
    pub const TDF_NO_DEFAULT_RADIO_BUTTON: u32 = 16384;
    pub const TDF_NO_SET_FOREGROUND: u32 = 65536;
    pub const TDF_POSITION_RELATIVE_TO_WINDOW: u32 = 4096;
    pub const TDF_SHOW_MARQUEE_PROGRESS_BAR: u32 = 1024;
    pub const TDF_SHOW_PROGRESS_BAR: u32 = 512;
    pub const TDF_SIZE_TO_CONTENT: u32 = 16777216;
    pub const TDF_USE_COMMAND_LINKS: u32 = 16;
    pub const TDF_USE_COMMAND_LINKS_NO_ICON: u32 = 32;
    pub const TDF_USE_HICON_FOOTER: u32 = 4;
    pub const TDF_USE_HICON_MAIN: u32 = 2;
    pub const TDF_VERIFICATION_FLAG_CHECKED: u32 = 256;
    pub const TDM_CLICK_BUTTON: u32 = 1126;
    pub const TDM_CLICK_RADIO_BUTTON: u32 = 1134;
    pub const TDM_CLICK_VERIFICATION: u32 = 1137;
    pub const TDM_ENABLE_BUTTON: u32 = 1135;
    pub const TDM_ENABLE_RADIO_BUTTON: u32 = 1136;
    pub const TDM_NAVIGATE_PAGE: u32 = 1125;
    pub const TDM_SET_BUTTON_ELEVATION_REQUIRED_STATE: u32 = 1139;
    pub const TDM_SET_ELEMENT_TEXT: u32 = 1132;
    pub const TDM_SET_MARQUEE_PROGRESS_BAR: u32 = 1127;
    pub const TDM_SET_PROGRESS_BAR_MARQUEE: u32 = 1131;
    pub const TDM_SET_PROGRESS_BAR_POS: u32 = 1130;
    pub const TDM_SET_PROGRESS_BAR_RANGE: u32 = 1129;
    pub const TDM_SET_PROGRESS_BAR_STATE: u32 = 1128;
    pub const TDM_UPDATE_ELEMENT_TEXT: u32 = 1138;
    pub const TDM_UPDATE_ICON: u32 = 1140;
    pub const TDN_BUTTON_CLICKED: u32 = 2;
    pub const TDN_CREATED: u32 = 0;
    pub const TDN_DESTROYED: u32 = 5;
    pub const TDN_DIALOG_CONSTRUCTED: u32 = 7;
    pub const TDN_EXPANDO_BUTTON_CLICKED: u32 = 10;
    pub const TDN_HELP: u32 = 9;
    pub const TDN_HYPERLINK_CLICKED: u32 = 3;
    pub const TDN_NAVIGATED: u32 = 1;
    pub const TDN_RADIO_BUTTON_CLICKED: u32 = 6;
    pub const TDN_TIMER: u32 = 4;
    pub const TDN_VERIFICATION_CLICKED: u32 = 8;
    pub const TDE_CONTENT: u32 = 0;
    pub const TDE_EXPANDED_INFORMATION: u32 = 1;
    pub const TDE_FOOTER: u32 = 2;
    pub const TDE_MAIN_INSTRUCTION: u32 = 3;
    pub const TDCBF_ABORT_BUTTON: u32 = 65536;
    pub const TDCBF_CANCEL_BUTTON: u32 = 8;
    pub const TDCBF_CLOSE_BUTTON: u32 = 32;
    pub const TDCBF_CONTINUE_BUTTON: u32 = 524288;
    pub const TDCBF_HELP_BUTTON: u32 = 1048576;
    pub const TDCBF_IGNORE_BUTTON: u32 = 131072;
    pub const TDCBF_NO_BUTTON: u32 = 4;
    pub const TDCBF_OK_BUTTON: u32 = 1;
    pub const TDCBF_RETRY_BUTTON: u32 = 16;
    pub const TDCBF_TRYAGAIN_BUTTON: u32 = 262144;
    pub const TDCBF_YES_BUTTON: u32 = 2;
    pub const LIF_ITEMID: u32 = 4;
    pub const LIF_ITEMINDEX: u32 = 1;
    pub const LIF_STATE: u32 = 2;
    pub const LIF_URL: u32 = 8;
    pub const LIS_DEFAULTCOLORS: u32 = 16;
    pub const LIS_ENABLED: u32 = 2;
    pub const LIS_FOCUSED: u32 = 1;
    pub const LIS_HOTTRACK: u32 = 8;
    pub const LIS_VISITED: u32 = 4;
    pub const LM_GETIDEALHEIGHT: u32 = 1793;
    pub const LM_GETIDEALSIZE: u32 = 1793;
    pub const LM_GETITEM: u32 = 1795;
    pub const LM_HITTEST: u32 = 1792;
    pub const LM_SETITEM: u32 = 1794;
    pub const LWS_IGNORERETURN: u32 = 2;
    pub const LWS_NOPREFIX: u32 = 4;
    pub const LWS_RIGHT: u32 = 32;
    pub const LWS_TRANSPARENT: u32 = 1;
    pub const LWS_USECUSTOMTEXT: u32 = 16;
    pub const LWS_USEVISUALSTYLE: u32 = 8;
    pub const CC_ANYCOLOR: u32 = 256;
    pub const CC_ENABLEHOOK: u32 = 16;
    pub const CC_ENABLETEMPLATE: u32 = 32;
    pub const CC_ENABLETEMPLATEHANDLE: u32 = 64;
    pub const CC_FULLOPEN: u32 = 2;
    pub const CC_PREVENTFULLOPEN: u32 = 4;
    pub const CC_RGBINIT: u32 = 1;
    pub const CC_SHOWHELP: u32 = 8;
    pub const CC_SOLIDCOLOR: u32 = 128;
    pub const CF_ANSIONLY: u32 = 1024;
    pub const CF_APPLY: u32 = 512;
    pub const CF_BOTH: u32 = 3;
    pub const CF_EFFECTS: u32 = 256;
    pub const CF_ENABLEHOOK: u32 = 8;
    pub const CF_ENABLETEMPLATE: u32 = 16;
    pub const CF_ENABLETEMPLATEHANDLE: u32 = 32;
    pub const CF_FIXEDPITCHONLY: u32 = 16384;
    pub const CF_FORCEFONTEXIST: u32 = 65536;
    pub const CF_INACTIVEFONTS: u32 = 33554432;
    pub const CF_INITTOLOGFONTSTRUCT: u32 = 64;
    pub const CF_LIMITSIZE: u32 = 8192;
    pub const CF_NOFACESEL: u32 = 524288;
    pub const CF_NOOEMFONTS: u32 = 2048;
    pub const CF_NOSCRIPTSEL: u32 = 8388608;
    pub const CF_NOSIMULATIONS: u32 = 4096;
    pub const CF_NOSIZESEL: u32 = 2097152;
    pub const CF_NOSTYLESEL: u32 = 1048576;
    pub const CF_NOVECTORFONTS: u32 = 2048;
    pub const CF_NOVERTFONTS: u32 = 16777216;
    pub const CF_PRINTERFONTS: u32 = 2;
    pub const CF_SCALABLEONLY: u32 = 131072;
    pub const CF_SCREENFONTS: u32 = 1;
    pub const CF_SCRIPTSONLY: u32 = 1024;
    pub const CF_SELECTSCRIPT: u32 = 4194304;
    pub const CF_SHOWHELP: u32 = 4;
    pub const CF_TTONLY: u32 = 262144;
    pub const CF_USESTYLE: u32 = 128;
    pub const CF_WYSIWYG: u32 = 32768;
    pub const CDERR_DIALOGFAILURE: u32 = 65535;
    pub const CDERR_FINDRESFAILURE: u32 = 6;
    pub const CDERR_GENERALCODES: u32 = 0;
    pub const CDERR_INITIALIZATION: u32 = 2;
    pub const CDERR_LOADRESFAILURE: u32 = 7;
    pub const CDERR_LOADSTRFAILURE: u32 = 5;
    pub const CDERR_LOCKRESFAILURE: u32 = 8;
    pub const CDERR_MEMALLOCFAILURE: u32 = 9;
    pub const CDERR_MEMLOCKFAILURE: u32 = 10;
    pub const CDERR_NOHINSTANCE: u32 = 4;
    pub const CDERR_NOHOOK: u32 = 11;
    pub const CDERR_NOTEMPLATE: u32 = 3;
    pub const CDERR_REGISTERMSGFAIL: u32 = 12;
    pub const CDERR_STRUCTSIZE: u32 = 1;
    pub const CFERR_CHOOSEFONTCODES: u32 = 8192;
    pub const CFERR_MAXLESSTHANMIN: u32 = 8194;
    pub const CFERR_NOFONTS: u32 = 8193;
    pub const PD_ALLPAGES: u32 = 0;
    pub const PD_COLLATE: u32 = 16;
    pub const PD_CURRENTPAGE: u32 = 4194304;
    pub const PD_DISABLEPRINTTOFILE: u32 = 524288;
    pub const PD_ENABLEPRINTHOOK: u32 = 4096;
    pub const PD_ENABLEPRINTTEMPLATE: u32 = 16384;
    pub const PD_ENABLEPRINTTEMPLATEHANDLE: u32 = 65536;
    pub const PD_ENABLESETUPHOOK: u32 = 8192;
    pub const PD_ENABLESETUPTEMPLATE: u32 = 32768;
    pub const PD_ENABLESETUPTEMPLATEHANDLE: u32 = 131072;
    pub const PD_EXCLUSIONFLAGS: u32 = 16777216;
    pub const PD_HIDEPRINTTOFILE: u32 = 1048576;
    pub const PD_NOCURRENTPAGE: u32 = 8388608;
    pub const PD_NONETWORKBUTTON: u32 = 2097152;
    pub const PD_NOPAGENUMS: u32 = 8;
    pub const PD_NOSELECTION: u32 = 4;
    pub const PD_NOWARNING: u32 = 128;
    pub const PD_PAGENUMS: u32 = 2;
    pub const PD_PRINTSETUP: u32 = 64;
    pub const PD_PRINTTOFILE: u32 = 32;
    pub const PD_RESULT_APPLY: u32 = 2;
    pub const PD_RESULT_CANCEL: u32 = 0;
    pub const PD_RESULT_PRINT: u32 = 1;
    pub const PD_RETURNDC: u32 = 256;
    pub const PD_RETURNDEFAULT: u32 = 1024;
    pub const PD_RETURNIC: u32 = 512;
    pub const PD_SELECTION: u32 = 1;
    pub const PD_SHOWHELP: u32 = 2048;
    pub const PD_USEDEVMODECOPIES: u32 = 262144;
    pub const PD_USEDEVMODECOPIESANDCOLLATE: u32 = 262144;
    pub const PD_USELARGETEMPLATE: u32 = 268435456;
    pub const PDERR_CREATEICFAILURE: u32 = 4106;
    pub const PDERR_DEFAULTDIFFERENT: u32 = 4108;
    pub const PDERR_DNDMMISMATCH: u32 = 4105;
    pub const PDERR_GETDEVMODEFAIL: u32 = 4101;
    pub const PDERR_INITFAILURE: u32 = 4102;
    pub const PDERR_LOADDRVFAILURE: u32 = 4100;
    pub const PDERR_NODEFAULTPRN: u32 = 4104;
    pub const PDERR_NODEVICES: u32 = 4103;
    pub const PDERR_PARSEFAILURE: u32 = 4098;
    pub const PDERR_PRINTERCODES: u32 = 4096;
    pub const PDERR_PRINTERNOTFOUND: u32 = 4107;
    pub const PDERR_RETDEFFAILURE: u32 = 4099;
    pub const PDERR_SETUPFAILURE: u32 = 4097;
    pub const PSD_DEFAULTMINMARGINS: u32 = 0;
    pub const PSD_DISABLEMARGINS: u32 = 16;
    pub const PSD_DISABLEORIENTATION: u32 = 256;
    pub const PSD_DISABLEPAGEPAINTING: u32 = 524288;
    pub const PSD_DISABLEPAPER: u32 = 512;
    pub const PSD_DISABLEPRINTER: u32 = 32;
    pub const PSD_ENABLEPAGEPAINTHOOK: u32 = 262144;
    pub const PSD_ENABLEPAGESETUPHOOK: u32 = 8192;
    pub const PSD_ENABLEPAGESETUPTEMPLATE: u32 = 32768;
    pub const PSD_ENABLEPAGESETUPTEMPLATEHANDLE: u32 = 131072;
    pub const PSD_INHUNDREDTHSOFMILLIMETERS: u32 = 8;
    pub const PSD_INTHOUSANDTHSOFINCHES: u32 = 4;
    pub const PSD_INWININIINTLMEASURE: u32 = 0;
    pub const PSD_MARGINS: u32 = 2;
    pub const PSD_MINMARGINS: u32 = 1;
    pub const PSD_NONETWORKBUTTON: u32 = 2097152;
    pub const PSD_NOWARNING: u32 = 128;
    pub const PSD_RETURNDEFAULT: u32 = 1024;
    pub const PSD_SHOWHELP: u32 = 2048;
    pub const REGULAR_FONTTYPE: u32 = 1024;
    pub const BOLD_FONTTYPE: u32 = 256;
    pub const ITALIC_FONTTYPE: u32 = 512;
    pub const SCREEN_FONTTYPE: u32 = 8192;
}
