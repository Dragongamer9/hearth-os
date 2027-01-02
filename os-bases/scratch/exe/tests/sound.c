// Plays a tone each way Windows has: sound.exe WAY HERTZ SECONDS. What comes out at the other end is recorded and looked at by heard.py.
#define COBJMACROS
#define DIRECTSOUND_VERSION 0x0800
#include <initguid.h>
#include <windows.h>
#include <mmsystem.h>
#include <mmreg.h>
#include <mmdeviceapi.h>
#include <audioclient.h>
#include <dsound.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

static int wrong = 0;
#define CHECK(x) do { HRESULT r_ = (HRESULT)(x); if (r_ != 0) { wrong++; printf("WRONG line %d: %s gave %#lx\n", __LINE__, #x, (long)r_); } } while (0)
#define SURE(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
DEFINE_GUID(OUR_CLIENT, 0x1cb9ad4c, 0xdbfa, 0x4c32, 0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2);
DEFINE_GUID(OUR_CLIENT3, 0x7ed4ee07, 0x8e67, 0x4cd4, 0x8c, 0x1a, 0x2b, 0x7a, 0x59, 0x87, 0xad, 0x42);
DEFINE_GUID(OUR_RENDER, 0xf294acfc, 0x3146, 0x4483, 0xa7, 0xbf, 0xad, 0xdc, 0xa7, 0xc2, 0x60, 0xe2);
DEFINE_GUID(OUR_CAPTURE, 0xc8adbd64, 0xe71e, 0x48a0, 0xa4, 0xde, 0x18, 0x5c, 0x39, 0x5c, 0xd3, 0x17);
DEFINE_GUID(OUR_CLOCK, 0xcd63314f, 0x3fba, 0x4a1b, 0x81, 0x2c, 0xef, 0x96, 0x35, 0x87, 0x28, 0xe7);
static double hertz, seconds; static unsigned long long at;
static double next(int rate) { return 0.25 * sin(6.283185307179586 * hertz * (double)at++ / rate); }
static void *slot(void *o, int n) { return (*(void ***)o)[n]; }

static void wasapi(int kind) {
    IMMDeviceEnumerator *e; IMMDevice *d; IAudioClient *c; IAudioRenderClient *r; IAudioClock *k; WAVEFORMATEX *m; UINT32 n, pad; BYTE *b; HANDLE go = 0; LPWSTR id;
    CHECK(CoInitializeEx(0, COINIT_MULTITHREADED));
    CHECK(CoCreateInstance(&CLSID_MMDeviceEnumerator, 0, CLSCTX_ALL, &IID_IMMDeviceEnumerator, (void **)&e));
    CHECK(IMMDeviceEnumerator_GetDefaultAudioEndpoint(e, eRender, eConsole, &d)); CHECK(IMMDevice_GetId(d, &id)); printf("device %ls\n", id); CoTaskMemFree(id);
    CHECK(IMMDevice_Activate(d, kind == 2 ? &OUR_CLIENT3 : &OUR_CLIENT, CLSCTX_ALL, 0, (void **)&c));
    CHECK(IAudioClient_GetMixFormat(c, &m)); printf("mix %lu Hz, %d speakers\n", m->nSamplesPerSec, m->nChannels); SURE(m->wFormatTag == WAVE_FORMAT_EXTENSIBLE && m->wBitsPerSample == 32);
    // as the device mixes, or an ordinary one the system has to turn into that
    WAVEFORMATEX own = { WAVE_FORMAT_PCM, 1, 44100, 88200, 2, 16, 0 }; if (kind == 1) *m = own;
    int rate = m->nSamplesPerSec, ch = m->nChannels; UINT32 each = rate / 100;
    if (kind == 2) {
        UINT32 a, s, lo, hi; HRESULT (WINAPI *ask)(void *, const WAVEFORMATEX *, UINT32 *, UINT32 *, UINT32 *, UINT32 *) = slot(c, 18); CHECK(ask(c, m, &a, &s, &lo, &hi)); printf("periods %u %u %u %u\n", a, s, lo, hi); each = lo;
        HRESULT (WINAPI *begin)(void *, DWORD, UINT32, const WAVEFORMATEX *, LPCGUID) = slot(c, 20); CHECK(begin(c, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, each, m, 0));
    } else CHECK(IAudioClient_Initialize(c, AUDCLNT_SHAREMODE_SHARED, kind == 0 ? AUDCLNT_STREAMFLAGS_EVENTCALLBACK : 0x80000000u, kind == 0 ? 0 : 1000000, 0, m, 0));
    SURE(IAudioClient_Initialize(c, AUDCLNT_SHAREMODE_SHARED, 0, 0, 0, m, 0) == (HRESULT)0x88890002);
    CHECK(IAudioClient_GetBufferSize(c, &n)); printf("room %u\n", n); SURE(n >= each * 2);
    if (kind != 1) { SURE(IAudioClient_Start(c) == (HRESULT)0x88890014); go = CreateEventW(0, 0, 0, 0); CHECK(IAudioClient_SetEventHandle(c, go)); }
    CHECK(IAudioClient_GetService(c, &OUR_RENDER, (void **)&r)); CHECK(IAudioClient_GetService(c, &OUR_CLOCK, (void **)&k));
    SURE(IAudioClient_GetService(c, &OUR_CAPTURE, (void **)&b) == (HRESULT)0x88890003);
    SURE(IAudioRenderClient_GetBuffer(r, n + 1, &b) == (HRESULT)0x88890006);
    unsigned long long all = (unsigned long long)(seconds * rate), was = 0, now, f; int begun = 0; DWORD t0 = 0; CHECK(IAudioClock_GetFrequency(k, &f));
    while (at < all) {
        if (begun) { if (go) { if (WaitForSingleObject(go, 2000)) { wrong++; printf("WRONG: nobody said it's time\n"); break; } } else Sleep(30); }
        CHECK(IAudioClient_GetCurrentPadding(c, &pad)); UINT32 can = n - pad; if (can > all - at) can = (UINT32)(all - at);
        if (can) { CHECK(IAudioRenderClient_GetBuffer(r, can, &b)); for (UINT32 i = 0; i < can; i++) { double s = next(rate); for (int j = 0; j < ch; j++) if (kind == 1) ((short *)b)[i * ch + j] = (short)lrint(s * 32767); else ((float *)b)[i * ch + j] = (float)s; } CHECK(IAudioRenderClient_ReleaseBuffer(r, can, 0)); }
        if (!begun) { CHECK(IAudioClient_GetCurrentPadding(c, &pad)); SURE(pad == can); CHECK(IAudioClient_Start(c)); begun = 1; t0 = GetTickCount(); }
        CHECK(IAudioClock_GetPosition(k, &now, 0)); SURE(now >= was && now <= at * f / rate); was = now;
    }
    for (int i = 0; i < 200; i++) { CHECK(IAudioClient_GetCurrentPadding(c, &pad)); if (!pad) break; Sleep(5); } SURE(!pad);
    Sleep(300); CHECK(IAudioClock_GetPosition(k, &now, 0)); printf("heard %.3f s after %lu ms\n", (double)now / f, GetTickCount() - t0); SURE(fabs((double)now / f - seconds) < 0.005);
    CHECK(IAudioClient_Stop(c)); CHECK(IAudioClient_Reset(c)); CHECK(IAudioClock_GetPosition(k, &now, 0)); SURE(now == 0);
    IAudioClock_Release(k); IAudioRenderClient_Release(r); SURE(IAudioClient_Release(c) == 0); IMMDevice_Release(d); IMMDeviceEnumerator_Release(e); CoTaskMemFree(m);
}

static HANDLE done; static volatile LONG opened, closed, finished;
static void CALLBACK told(HWAVEOUT h, UINT m, DWORD_PTR with, DWORD_PTR a, DWORD_PTR b) { if (m == WOM_OPEN) opened++; if (m == WOM_CLOSE) closed++; if (m == WOM_DONE) { finished++; SURE(((WAVEHDR *)a)->dwFlags & WHDR_DONE); ReleaseSemaphore((HANDLE)with, 1, 0); } }
static void waveout(void) {
    WAVEFORMATEX f = { WAVE_FORMAT_PCM, 1, 22050, 44100, 2, 16, 0 }; HWAVEOUT h; static short b[4][1102]; WAVEHDR w[4]; WAVEOUTCAPSA c; MMTIME t; int n = 0;
    SURE(waveOutGetNumDevs() > 0); CHECK(waveOutGetDevCapsA(0, &c, sizeof c)); printf("%s, %d speakers\n", c.szPname, c.wChannels);
    f.nBlockAlign = 3; SURE(waveOutOpen(0, WAVE_MAPPER, &f, 0, 0, WAVE_FORMAT_QUERY) == WAVERR_BADFORMAT); f.nBlockAlign = 2; CHECK(waveOutOpen(0, WAVE_MAPPER, &f, 0, 0, WAVE_FORMAT_QUERY));
    done = CreateSemaphoreW(0, 0, 100, 0); CHECK(waveOutOpen(&h, WAVE_MAPPER, &f, (DWORD_PTR)told, (DWORD_PTR)done, CALLBACK_FUNCTION)); SURE(opened == 1);
    unsigned long long all = (unsigned long long)(seconds * f.nSamplesPerSec); memset(w, 0, sizeof w);
    SURE(waveOutWrite(h, &w[0], sizeof w[0]) == WAVERR_UNPREPARED);
    for (int i = 0; i < 4; i++) { w[i].lpData = (LPSTR)b[i]; w[i].dwBufferLength = sizeof b[i]; CHECK(waveOutPrepareHeader(h, &w[i], sizeof w[i])); ReleaseSemaphore(done, 1, 0); }
    DWORD t0 = GetTickCount();
    while (at < all) { SURE(WaitForSingleObject(done, 1000) == 0); WAVEHDR *x = &w[n++ % 4]; int k = 0; for (; k < 1102 && at < all; k++) ((short *)x->lpData)[k] = (short)lrint(next(f.nSamplesPerSec) * 32767); x->dwBufferLength = k * 2; CHECK(waveOutWrite(h, x, sizeof *x)); }
    SURE(waveOutClose(h) == WAVERR_STILLPLAYING);
    while (finished < n && GetTickCount() - t0 < 6000) Sleep(5);
    t.wType = TIME_SAMPLES; CHECK(waveOutGetPosition(h, &t, sizeof t)); printf("%d blocks in %lu ms, at %lu\n", (int)finished, GetTickCount() - t0, t.u.sample);
    SURE(finished == n && llabs((long long)t.u.sample - (long long)all) < 50); SURE(fabs((GetTickCount() - t0) / 1000.0 - seconds) < 0.25);
    for (int i = 0; i < 4; i++) CHECK(waveOutUnprepareHeader(h, &w[i], sizeof w[i])); CHECK(waveOutReset(h)); CHECK(waveOutClose(h)); SURE(closed == 1); SURE(waveOutClose(h) == MMSYSERR_INVALHANDLE);
}

static char *wav(int rate, DWORD *size) {
    DWORD n = (DWORD)(seconds * rate), d = n * 2; char *b = malloc(44 + d); WAVEFORMATEX f = { WAVE_FORMAT_PCM, 1, rate, rate * 2, 2, 16, 0 }; DWORD k = 36 + d, s = 16;
    memcpy(b, "RIFF", 4); memcpy(b + 4, &k, 4); memcpy(b + 8, "WAVEfmt ", 8); memcpy(b + 16, &s, 4); memcpy(b + 20, &f, 16); memcpy(b + 36, "data", 4); memcpy(b + 40, &d, 4);
    for (DWORD i = 0; i < n; i++) ((short *)(b + 44))[i] = (short)lrint(next(rate) * 32767); *size = 44 + d; return b;
}
static void playsound(void) {
    DWORD n; char *b = wav(44100, &n); FILE *f = fopen("tone.wav", "wb"); fwrite(b, 1, n, f); fclose(f);
    SURE(PlaySoundA("tone", 0, SND_FILENAME | SND_SYNC)); SURE(!PlaySoundA("no such sound", 0, SND_FILENAME | SND_NODEFAULT)); SURE(!PlaySoundA("rubbish-rubbish-rubbish-rubbish", 0, SND_MEMORY));
    // the same file the long way
    HMMIO h = mmioOpenA("tone.wav", 0, MMIO_READ); MMCKINFO r, c; SURE(h); r.fccType = mmioFOURCC('W', 'A', 'V', 'E'); CHECK(mmioDescend(h, &r, 0, MMIO_FINDRIFF)); c.ckid = mmioFOURCC('f', 'm', 't', ' '); CHECK(mmioDescend(h, &c, &r, MMIO_FINDCHUNK)); WAVEFORMATEX w; SURE(mmioRead(h, (char *)&w, 16) == 16 && w.nSamplesPerSec == 44100); CHECK(mmioAscend(h, &c, 0)); c.ckid = mmioFOURCC('d', 'a', 't', 'a'); CHECK(mmioDescend(h, &c, &r, MMIO_FINDCHUNK)); SURE(c.cksize == n - 44); CHECK(mmioClose(h, 0));
}

static volatile LONG beats; static void CALLBACK beat(UINT i, UINT m, DWORD_PTR with, DWORD_PTR a, DWORD_PTR b) { InterlockedIncrement(&beats); }
static void timers(void) {
    TIMECAPS c; CHECK(timeGetDevCaps(&c, sizeof c)); CHECK(timeBeginPeriod(1)); DWORD t = timeGetTime(); UINT i = timeSetEvent(10, 1, beat, 0, TIME_PERIODIC); SURE(i); Sleep(1000); CHECK(timeKillEvent(i)); LONG n = beats; Sleep(50);
    printf("%ld beats in %lu ms\n", n, timeGetTime() - t); SURE(n >= 90 && n <= 103 && beats == n); SURE(timeKillEvent(i) == TIMERR_NOCANDO);
    HANDLE e = CreateEventW(0, 0, 0, 0); SURE(timeSetEvent(20, 1, (LPTIMECALLBACK)e, 0, TIME_ONESHOT | TIME_CALLBACK_EVENT_SET)); SURE(WaitForSingleObject(e, 500) == 0 && WaitForSingleObject(e, 60) == WAIT_TIMEOUT); timeEndPeriod(1);
}

static BOOL CALLBACK seen(LPGUID g, LPCSTR d, LPCSTR m, LPVOID n) { printf("DirectSound: %s\n", d); ++*(int *)n; return TRUE; }
static void dsound(int how) {
    LPDIRECTSOUND8 s; LPDIRECTSOUNDBUFFER b, b2, first; LPDIRECTSOUNDNOTIFY m; WAVEFORMATEX f = { WAVE_FORMAT_PCM, 1, 44100, 88200, 2, 16, 0 }; DSBUFFERDESC d = { sizeof d }; void *p, *q; DWORD n, k, st; int many = 0;
    CHECK(DirectSoundEnumerateA(seen, &many)); SURE(many >= 2); CHECK(DirectSoundCreate8(0, &s, 0)); CHECK(IDirectSound8_SetCooperativeLevel(s, (HWND)1, DSSCL_PRIORITY));
    DSCAPS caps = { sizeof caps }; CHECK(IDirectSound8_GetCaps(s, &caps)); d.dwFlags = DSBCAPS_PRIMARYBUFFER | DSBCAPS_CTRLVOLUME; CHECK(IDirectSound8_CreateSoundBuffer(s, &d, &first, 0)); CHECK(IDirectSoundBuffer_SetFormat(first, &f));
    d.dwFlags = DSBCAPS_GLOBALFOCUS | DSBCAPS_GETCURRENTPOSITION2 | DSBCAPS_CTRLPOSITIONNOTIFY | DSBCAPS_CTRLVOLUME | DSBCAPS_CTRLFREQUENCY; d.lpwfxFormat = &f;
    unsigned long long all = (unsigned long long)(seconds * 44100);
    if (how == 0) {
        // the whole of it at once, written down half as fine as the device plays: the pitch has to come out right
        d.dwBufferBytes = (DWORD)(all * 2) / 2 * 2; f.nSamplesPerSec = 22050; f.nAvgBytesPerSec = 44100; all /= 2; d.dwBufferBytes = (DWORD)all * 2;
        CHECK(IDirectSound8_CreateSoundBuffer(s, &d, &b, 0)); CHECK(IDirectSoundBuffer_Lock(b, 0, 0, &p, &n, &q, &k, DSBLOCK_ENTIREBUFFER)); SURE(n == d.dwBufferBytes && !q);
        for (unsigned long long i = 0; i < all; i++) ((short *)p)[i] = (short)lrint(next(22050) * 2 * 32767); CHECK(IDirectSoundBuffer_Unlock(b, p, n, q, k));
        CHECK(IDirectSound8_DuplicateSoundBuffer(s, b, &b2)); SURE(IDirectSoundBuffer_SetPan(b2, 5) == DSERR_CONTROLUNAVAIL); IDirectSoundBuffer_Release(b);
        // half as loud again (-6.02 dB): what's heard is as loud as every other way
        CHECK(IDirectSoundBuffer_SetVolume(b2, -602)); CHECK(IDirectSoundBuffer_Play(b2, 0, 0, 0)); DWORD t0 = GetTickCount();
        do { Sleep(10); CHECK(IDirectSoundBuffer_GetStatus(b2, &st)); } while ((st & DSBSTATUS_PLAYING) && GetTickCount() - t0 < 8000);
        printf("played for %lu ms\n", GetTickCount() - t0); SURE(fabs((GetTickCount() - t0) / 1000.0 - seconds) < 0.15); Sleep(50); IDirectSoundBuffer_Release(b2);
    } else {
        // a round of 200 ms, filled half by half as each is over
        DWORD half = 8820; d.dwBufferBytes = half * 2; CHECK(IDirectSound8_CreateSoundBuffer(s, &d, &b, 0)); CHECK(IDirectSoundBuffer_QueryInterface(b, &IID_IDirectSoundNotify, (void **)&m));
        HANDLE e[2] = { CreateEventW(0, 0, 0, 0), CreateEventW(0, 0, 0, 0) }; DSBPOSITIONNOTIFY w[2] = { { 0, e[1] }, { half, e[0] } }; CHECK(IDirectSoundNotify_SetNotificationPositions(m, 2, w)); IDirectSoundNotify_Release(m);
        int i = 0, quiet = 0; CHECK(IDirectSoundBuffer_Lock(b, 0, half * 2, &p, &n, &q, &k, 0)); for (DWORD j = 0; j < half; j++) ((short *)p)[j] = (short)lrint(next(44100) * 32767); CHECK(IDirectSoundBuffer_Unlock(b, p, n, q, k));
        // (the first half's beginning is passed at once)
        CHECK(IDirectSoundBuffer_Play(b, 0, 0, DSBPLAY_LOOPING)); SURE(WaitForSingleObject(e[1], 1000) == 0);
        while (quiet < 2) { SURE(WaitForSingleObject(e[i & 1], 1000) == 0); DWORD play, write; CHECK(IDirectSoundBuffer_GetCurrentPosition(b, &play, &write)); SURE(play / half != (DWORD)(i & 1));
            CHECK(IDirectSoundBuffer_Lock(b, (i & 1) * half, half, &p, &n, &q, &k, 0)); SURE(n == half); if (at >= all) quiet++; for (DWORD j = 0; j < half / 2; j++) ((short *)p)[j] = at < all ? (short)lrint(next(44100) * 32767) : 0; CHECK(IDirectSoundBuffer_Unlock(b, p, n, q, k)); i++; }
        CHECK(IDirectSoundBuffer_Stop(b)); IDirectSoundBuffer_Release(b);
    }
    IDirectSoundBuffer_Release(first); SURE(IDirectSound8_Release(s) == 0);
}

// XAudio2 by its tables, as both versions have them (the headers here only know the newest).
#pragma pack(push, 1)
typedef struct { UINT32 flags, bytes; const BYTE *data; UINT32 begin, length, loop, looplength, loops; void *with; } XBUF;
typedef struct { void *with; UINT32 queued; UINT64 played; } XSTATE;
#pragma pack(pop)
static volatile LONG ends, starts, streams;
static void WINAPI v_pass(void *t, UINT32 n) {} static void WINAPI v_passend(void *t) {} static void WINAPI v_stream(void *t) { streams++; } static void WINAPI v_start(void *t, void *c) { starts++; } static void WINAPI v_end(void *t, void *c) { ends += c == (void *)0x77; ReleaseSemaphore(done, 1, 0); } static void WINAPI v_loop(void *t, void *c) {} static void WINAPI v_error(void *t, void *c, HRESULT e) { wrong++; printf("WRONG: a voice's error %#lx\n", (long)e); }
static void *v_table[] = { v_pass, v_passend, v_stream, v_start, v_end, v_loop, v_error }; static void *v_told = v_table;
static void xaudio(int old) {
    void *x = 0, *master = 0, *voice = 0; int o = old ? 3 : 0; WAVEFORMATEX f = { WAVE_FORMAT_IEEE_FLOAT, 1, 32000, 128000, 4, 32, 0 };
    if (old) { static const GUID c = { 0x5a508685, 0xa254, 0x4fba, { 0x9b, 0x82, 0x9a, 0x24, 0xb0, 0x03, 0x06, 0xaf } }, i = { 0x8bcf1f58, 0x9fe7, 0x4583, { 0x8a, 0xc6, 0xe2, 0xad, 0xc4, 0x65, 0xc8, 0xbb } }; UINT32 n = 0;
        CHECK(CoInitializeEx(0, COINIT_MULTITHREADED)); CHECK(CoCreateInstance(&c, 0, CLSCTX_ALL, &i, &x)); if (!x) return; CHECK(((HRESULT (WINAPI *)(void *, UINT32, UINT32))slot(x, 5))(x, 0, 1)); CHECK(((HRESULT (WINAPI *)(void *, UINT32 *))slot(x, 3))(x, &n)); printf("%u devices\n", n); SURE(n > 0); }
    else { HMODULE l = LoadLibraryA("XAudio2_9.dll"); HRESULT (WINAPI *make)(void **, UINT32, UINT32) = (void *)GetProcAddress(l, "XAudio2Create"); SURE(make); if (!make) return; CHECK(make(&x, 0, 1)); if (!x) return; }
    if (old) CHECK(((HRESULT (WINAPI *)(void *, void **, UINT32, UINT32, UINT32, UINT32, void *))slot(x, 7 + o))(x, &master, 0, 0, 0, 0, 0)); else CHECK(((HRESULT (WINAPI *)(void *, void **, UINT32, UINT32, UINT32, LPCWSTR, void *, int))slot(x, 7))(x, &master, 0, 0, 0, 0, 0, 6));
    done = CreateSemaphoreW(0, 0, 100, 0);
    CHECK(((HRESULT (WINAPI *)(void *, void **, const WAVEFORMATEX *, UINT32, float, void *, void *, void *))slot(x, 5 + o))(x, &voice, &f, 0, 2.0f, &v_told, 0, 0)); if (!voice) return;
    unsigned long long all = (unsigned long long)(seconds * 32000); static float b[3][3200]; int n = 0; XSTATE st;
    CHECK(((HRESULT (WINAPI *)(void *, UINT32, UINT32))slot(voice, 19))(voice, 0, 0));
    while (at < all) { if (n > 2) SURE(WaitForSingleObject(done, 1000) == 0); float *to = b[n % 3]; int k = 0; while (k < 3200 && at < all) to[k++] = (float)next(32000); XBUF u = { at >= all ? 0x40 : 0, k * 4, (BYTE *)to, 0, 0, 0, 0, 0, (void *)0x77 }; CHECK(((HRESULT (WINAPI *)(void *, const XBUF *, void *))slot(voice, 21))(voice, &u, 0)); n++; }
    for (int i = 0; i < 400; i++) { ((void (WINAPI *)(void *, XSTATE *, UINT32))slot(voice, 25))(voice, &st, 0); if (!st.queued) break; Sleep(5); }
    // (what was played is counted anew after the last buffer of a stream)
    printf("%d buffers, %ld done, %llu samples\n", n, (long)ends, st.played); SURE(!st.queued && ends == n && starts == n && streams == 1 && st.played == 0); Sleep(200);
    ((void (WINAPI *)(void *))slot(voice, 18))(voice); ((void (WINAPI *)(void *))slot(master, 18))(master); ((ULONG (WINAPI *)(void *))slot(x, 2))(x);
}

// Hears what's played: a microphone there is none, so it listens to the speakers.
static void hear(void) {
    IMMDeviceEnumerator *e; IMMDevice *d; IAudioClient *c; IAudioCaptureClient *r; WAVEFORMATEX f = { WAVE_FORMAT_PCM, 1, 48000, 96000, 2, 16, 0 }; UINT32 n; BYTE *b; DWORD fl; HANDLE go = CreateEventW(0, 0, 0, 0);
    CHECK(CoInitializeEx(0, COINIT_MULTITHREADED)); CHECK(CoCreateInstance(&CLSID_MMDeviceEnumerator, 0, CLSCTX_ALL, &IID_IMMDeviceEnumerator, (void **)&e)); CHECK(IMMDeviceEnumerator_GetDefaultAudioEndpoint(e, eRender, eConsole, &d));
    CHECK(IMMDevice_Activate(d, &OUR_CLIENT, CLSCTX_ALL, 0, (void **)&c)); CHECK(IAudioClient_Initialize(c, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | 0x80000000u, 2000000, 0, &f, 0)); CHECK(IAudioClient_SetEventHandle(c, go)); CHECK(IAudioClient_GetService(c, &OUR_CAPTURE, (void **)&r)); CHECK(IAudioClient_Start(c));
    FILE *o = fopen("heard.raw", "wb"); unsigned long long got = 0; UINT64 pos, last = 0;
    while (got < seconds * 48000) { SURE(WaitForSingleObject(go, 2000) == 0); if (wrong) break; while (IAudioCaptureClient_GetBuffer(r, &b, &n, &fl, &pos, 0) == S_OK) { SURE(pos == last); last = pos + n; for (UINT32 i = 0; i < n; i++) { short s[2] = { ((short *)b)[i], ((short *)b)[i] }; fwrite(s, 4, 1, o); } got += n; CHECK(IAudioCaptureClient_ReleaseBuffer(r, n)); } }
    fclose(o); CHECK(IAudioClient_Stop(c)); printf("took %llu\n", got);
}

int main(int argc, char **argv) {
    setvbuf(stdout, 0, _IONBF, 0); const char *w = argv[1]; hertz = argc > 2 ? atof(argv[2]) : 440; seconds = argc > 3 ? atof(argv[3]) : 1;
    if (!strcmp(w, "event")) wasapi(0); else if (!strcmp(w, "timed")) wasapi(1); else if (!strcmp(w, "quick")) wasapi(2); else if (!strcmp(w, "wave")) waveout(); else if (!strcmp(w, "play")) playsound(); else if (!strcmp(w, "timers")) timers();
    else if (!strcmp(w, "ds")) dsound(0); else if (!strcmp(w, "dsloop")) dsound(1); else if (!strcmp(w, "xa27")) xaudio(1); else if (!strcmp(w, "xa29")) xaudio(0); else if (!strcmp(w, "hear")) hear(); else return 9;
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 0;
}
