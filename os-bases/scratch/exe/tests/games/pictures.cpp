// What a picture costs in Direct3D 9, without a game around it: the same file is a program for Windows, and one for Linux with DXVK's own build for it.
// It does for each picture what SDL does for an old game: a small picture is changed by the processor, drawn bigger into another, and that into the window.
// pictures.exe HOW_MANY DRAWS: instead a picture of thousands of things, each drawn by itself with its own texture and color, as big games have them.
// pictures.exe HOW_MANY DRAWS away: the same with all of them outside the window: what's left is what telling the graphics driver costs, not the drawing.
#include <d3d9.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
static double now() { LARGE_INTEGER a, f; QueryPerformanceCounter(&a); QueryPerformanceFrequency(&f); return (double)a.QuadPart / f.QuadPart * 1e3; }
static double busy() { FILETIME a, b, k, u; GetProcessTimes(GetCurrentProcess(), &a, &b, &k, &u); return ((k.dwHighDateTime + (double)u.dwHighDateTime) * 4294967296. + k.dwLowDateTime + u.dwLowDateTime) / 1e4; }
static HWND window(int w, int h) {
    WNDCLASSA c = {}; c.lpfnWndProc = DefWindowProcA; c.hInstance = GetModuleHandleA(0); c.lpszClassName = "pictures"; RegisterClassA(&c);
    RECT r = {0, 0, w, h}; AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, 0); return CreateWindowA("pictures", "Pictures", WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, r.right - r.left, r.bottom - r.top, 0, 0, c.hInstance, 0);
}
static void look() { MSG m; while (PeekMessageA(&m, 0, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageA(&m); } }
#else
#include <SDL2/SDL.h>
#include <time.h>
static double now() { timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static double busy() { timespec t; clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static HWND window(int w, int h) { SDL_Init(SDL_INIT_VIDEO); return (HWND)SDL_CreateWindow("Pictures", 50, 50, w, h, SDL_WINDOW_VULKAN | SDL_WINDOW_SHOWN); }
static void look() { SDL_Event e; while (SDL_PollEvent(&e)) {} }
#endif
#define MUST(x) do { HRESULT r_ = (x); if (FAILED(r_)) { printf("line %d: %#x\n", __LINE__, (unsigned)r_); fflush(stdout); exit(1); } } while (0)
struct V { float x, y, z, w; DWORD c; float u, v; };
static void square(IDirect3DDevice9 *d, IDirect3DTexture9 *t, float w, float h) {
    V v[4] = {{-.5f, -.5f, 0, 1, ~0u, 0, 0}, {w - .5f, -.5f, 0, 1, ~0u, 1, 0}, {-.5f, h - .5f, 0, 1, ~0u, 0, 1}, {w - .5f, h - .5f, 0, 1, ~0u, 1, 1}};
    d->SetTexture(0, t); MUST(d->DrawPrimitiveUP(D3DPT_TRIANGLESTRIP, 2, v, sizeof *v));
}
int main(int argc, char **argv) {
    enum { W = 960, H = 720, w = 320, h = 200 }; int many = argc > 1 ? atoi(argv[1]) : 2000, draws = argc > 2 ? atoi(argv[2]) : 0; float away = argc > 3 ? 4000.f : 0.f;
    HWND win = window(W, H); IDirect3D9 *d9 = Direct3DCreate9(D3D_SDK_VERSION); if (!win || !d9) { printf("no window or no Direct3D\n"); return 1; }
    D3DPRESENT_PARAMETERS pp = {}; pp.Windowed = TRUE; pp.SwapEffect = D3DSWAPEFFECT_DISCARD; pp.BackBufferFormat = D3DFMT_X8R8G8B8; pp.BackBufferWidth = W; pp.BackBufferHeight = H; pp.BackBufferCount = 1; pp.hDeviceWindow = win; pp.PresentationInterval = D3DPRESENT_INTERVAL_IMMEDIATE;
    IDirect3DDevice9 *d; MUST(d9->CreateDevice(0, D3DDEVTYPE_HAL, win, D3DCREATE_HARDWARE_VERTEXPROCESSING, &pp, &d));
    IDirect3DTexture9 *from, *small, *big; IDirect3DSurface9 *back, *to; MUST(d->CreateTexture(w, h, 1, 0, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &from, 0)); MUST(d->CreateTexture(w, h, 1, 0, D3DFMT_A8R8G8B8, D3DPOOL_DEFAULT, &small, 0)); MUST(d->CreateTexture(960, 800, 1, D3DUSAGE_RENDERTARGET, D3DFMT_A8R8G8B8, D3DPOOL_DEFAULT, &big, 0));
    MUST(big->GetSurfaceLevel(0, &to)); MUST(d->GetRenderTarget(0, &back)); d->SetFVF(D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1); d->SetRenderState(D3DRS_LIGHTING, FALSE); d->SetRenderState(D3DRS_CULLMODE, D3DCULL_NONE); d->SetRenderState(D3DRS_ZENABLE, FALSE);
    double t = 0, begun = 0, worked = 0;
    IDirect3DVertexBuffer9 *all = 0; IDirect3DTexture9 *of[8];
    if (draws) {
        MUST(d->CreateVertexBuffer(draws * 4 * sizeof(V), D3DUSAGE_WRITEONLY, D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1, D3DPOOL_DEFAULT, &all, 0)); V *v; MUST(all->Lock(0, 0, (void **)&v, 0));
        for (int k = 0; k < draws * 4; k++) { float x = away + (float)(k / 4 % 120 * 8), y = (float)(k / 4 / 120 * 8); int a = k & 1, b = k >> 1 & 1; V p = {x + a * 6, y + b * 6, 0, 1, ~0u, (float)a, (float)b}; v[k] = p; } MUST(all->Unlock());
        for (int k = 0; k < 8; k++) { D3DLOCKED_RECT l; MUST(d->CreateTexture(8, 8, 1, 0, D3DFMT_A8R8G8B8, D3DPOOL_MANAGED, &of[k], 0)); MUST(of[k]->LockRect(0, &l, 0, 0)); for (int y = 0; y < 8; y++) memset((char *)l.pBits + y * l.Pitch, 90 + k * 20, 32); MUST(of[k]->UnlockRect(0)); }
        d->SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE); d->SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_TEXTURE); d->SetTextureStageState(0, D3DTSS_COLORARG2, D3DTA_TFACTOR);
    }
    for (int i = draws ? -50 : -200; i < many; i++) {
        if (!i) { begun = now(); worked = busy(); }
        if (draws) {
            look(); MUST(d->BeginScene()); d->Clear(0, 0, D3DCLEAR_TARGET, 0, 1, 0); d->SetStreamSource(0, all, 0, sizeof(V));
            for (int k = 0; k < draws; k++) { d->SetTexture(0, of[k & 7]); d->SetRenderState(D3DRS_TEXTUREFACTOR, 0xff404040 + k * 0x10305 + i); MUST(d->DrawPrimitive(D3DPT_TRIANGLESTRIP, k * 4, 2)); }
            MUST(d->EndScene()); MUST(d->Present(0, 0, 0, 0)); continue;
        }
        look(); D3DLOCKED_RECT l; MUST(from->LockRect(0, &l, 0, 0)); for (int y = 0; y < h; y++) memset((char *)l.pBits + y * l.Pitch, i + y, w * 4); MUST(from->UnlockRect(0)); MUST(d->UpdateTexture(from, small));
        MUST(d->BeginScene()); d->SetRenderTarget(0, to); square(d, small, 960, 800); d->SetRenderTarget(0, back); d->Clear(0, 0, D3DCLEAR_TARGET, 0, 1, 0); square(d, big, W, H); MUST(d->EndScene()); MUST(d->Present(0, 0, 0, 0));
    }
    t = (now() - begun) / many; worked = (busy() - worked) / many; printf("%d pictures, %.3f ms each, the processor %.3f ms\n", many, t, worked); fflush(stdout); return 0;
}
