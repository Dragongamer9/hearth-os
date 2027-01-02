// Direct3D 9 without a window to show it in, the way the oldest games draw (no shaders of their own): a triangle, read back and looked at.
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#include "picture.h"
#define OK(x) do { HRESULT r_ = (x); MUST(SUCCEEDED(r_), "gave %#lx", (unsigned long)r_); } while (0)

int main(void) {
    enum { W = 320, H = 240 };
    IDirect3D9 *d9 = Direct3DCreate9(D3D_SDK_VERSION); MUST(d9);
    D3DADAPTER_IDENTIFIER9 id; OK(IDirect3D9_GetAdapterIdentifier(d9, 0, 0, &id)); printf("on %s (%s)\n", id.Description, id.DeviceName);
    D3DDISPLAYMODE dm; OK(IDirect3D9_GetAdapterDisplayMode(d9, 0, &dm)); IS(dm.Width >= 640 && dm.Height >= 480 && dm.RefreshRate > 0, "%ux%u %u", dm.Width, dm.Height, dm.RefreshRate); IS(IDirect3D9_GetAdapterModeCount(d9, 0, D3DFMT_X8R8G8B8) >= 1);
    D3DPRESENT_PARAMETERS pp = {0}; pp.Windowed = TRUE; pp.SwapEffect = D3DSWAPEFFECT_DISCARD; pp.BackBufferFormat = D3DFMT_X8R8G8B8; pp.BackBufferWidth = W; pp.BackBufferHeight = H; pp.BackBufferCount = 1;
    IDirect3DDevice9 *d; OK(IDirect3D9_CreateDevice(d9, 0, D3DDEVTYPE_HAL, 0, D3DCREATE_HARDWARE_VERTEXPROCESSING, &pp, &d));
    IDirect3DSurface9 *rt, *back; OK(IDirect3DDevice9_CreateRenderTarget(d, W, H, D3DFMT_A8R8G8B8, D3DMULTISAMPLE_NONE, 0, FALSE, &rt, 0)); OK(IDirect3DDevice9_CreateOffscreenPlainSurface(d, W, H, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &back, 0)); OK(IDirect3DDevice9_SetRenderTarget(d, 0, rt));
    struct { float x, y, z, w; DWORD c; } v[3] = {{W * .5f, H * .1f, 0, 1, 0xffff0000}, {W * .9f, H * .9f, 0, 1, 0xff00ff00}, {W * .1f, H * .9f, 0, 1, 0xff0000ff}};
    OK(IDirect3DDevice9_Clear(d, 0, 0, D3DCLEAR_TARGET, 0xff333333, 1, 0)); OK(IDirect3DDevice9_BeginScene(d));
    OK(IDirect3DDevice9_SetRenderState(d, D3DRS_LIGHTING, FALSE)); OK(IDirect3DDevice9_SetRenderState(d, D3DRS_CULLMODE, D3DCULL_NONE)); OK(IDirect3DDevice9_SetRenderState(d, D3DRS_ZENABLE, FALSE)); OK(IDirect3DDevice9_SetFVF(d, D3DFVF_XYZRHW | D3DFVF_DIFFUSE));
    OK(IDirect3DDevice9_DrawPrimitiveUP(d, D3DPT_TRIANGLELIST, 1, v, sizeof v[0])); OK(IDirect3DDevice9_EndScene(d)); OK(IDirect3DDevice9_GetRenderTargetData(d, rt, back));
    D3DLOCKED_RECT l; OK(IDirect3DSurface9_LockRect(back, &l, 0, D3DLOCK_READONLY)); picture("d3d9.png", l.pBits, W, H, l.Pitch, 1); triangle_is_right(l.pBits, W, H, l.Pitch, 1); IDirect3DSurface9_UnlockRect(back);
    // and drawn on the old way too, which goes through Windows' own drawing (32 bit programs have that only once they have windows)
    if (sizeof(void *) == 8 || GetProcAddress(GetModuleHandleA("gdi32.dll"), "D3DKMTCreateDCFromMemory")) { HDC h; RECT r = { 10, 10, 30, 30 }; OK(IDirect3DSurface9_GetDC(back, &h)); HBRUSH b = CreateSolidBrush(RGB(200, 100, 50)); FillRect(h, &r, b); DeleteObject(b); IS(GetPixel(h, 20, 20) == RGB(200, 100, 50), "%#lx", GetPixel(h, 20, 20)); OK(IDirect3DSurface9_ReleaseDC(back, h));
      OK(IDirect3DSurface9_LockRect(back, &l, 0, D3DLOCK_READONLY)); DWORD in = *(DWORD *)((char *)l.pBits + 29 * l.Pitch + 29 * 4), out = *(DWORD *)((char *)l.pBits + 30 * l.Pitch + 30 * 4); IDirect3DSurface9_UnlockRect(back); IS((in & 0xffffff) == 0xc86432 && (out & 0xffffff) == 0x333333, "%#lx %#lx", in, out); }
    IDirect3DSurface9_Release(rt); IDirect3DSurface9_Release(back); IDirect3DDevice9_Release(d); IDirect3D9_Release(d9);
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
