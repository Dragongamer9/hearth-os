// Direct3D 8 without a window to show it in, as games of 2001 draw: a triangle out of a vertex buffer, read back and looked at.
#define COBJMACROS
#include <windows.h>
#include <d3d8.h>
#include "picture.h"
#define OK(x) do { HRESULT r_ = (x); MUST(SUCCEEDED(r_), "gave %#lx", (unsigned long)r_); } while (0)

int main(void) {
    enum { W = 320, H = 240 };
    IDirect3D8 *(WINAPI *make)(UINT) = (void *)GetProcAddress(LoadLibraryA("d3d8.dll"), "Direct3DCreate8"); MUST(make); IDirect3D8 *d8 = make(D3D_SDK_VERSION); MUST(d8);
    D3DADAPTER_IDENTIFIER8 id; OK(IDirect3D8_GetAdapterIdentifier(d8, 0, D3DENUM_NO_WHQL_LEVEL, &id)); printf("on %s\n", id.Description);
    D3DDISPLAYMODE dm; OK(IDirect3D8_GetAdapterDisplayMode(d8, 0, &dm)); IS(dm.Width >= 640 && dm.Height >= 480, "%ux%u", dm.Width, dm.Height); D3DCAPS8 caps; OK(IDirect3D8_GetDeviceCaps(d8, 0, D3DDEVTYPE_HAL, &caps)); IS(caps.MaxTextureWidth >= 2048);
    D3DPRESENT_PARAMETERS pp = {0}; pp.Windowed = TRUE; pp.SwapEffect = D3DSWAPEFFECT_DISCARD; pp.BackBufferFormat = D3DFMT_X8R8G8B8; pp.BackBufferWidth = W; pp.BackBufferHeight = H; pp.BackBufferCount = 1;
    IDirect3DDevice8 *d; OK(IDirect3D8_CreateDevice(d8, 0, D3DDEVTYPE_HAL, 0, D3DCREATE_HARDWARE_VERTEXPROCESSING, &pp, &d)); printf("made\n"); fflush(stdout);
    IDirect3DSurface8 *rt, *back; OK(IDirect3DDevice8_CreateRenderTarget(d, W, H, D3DFMT_A8R8G8B8, D3DMULTISAMPLE_NONE, FALSE, &rt)); OK(IDirect3DDevice8_CreateImageSurface(d, W, H, D3DFMT_A8R8G8B8, &back)); OK(IDirect3DDevice8_SetRenderTarget(d, rt, 0));
    struct { float x, y, z, w; DWORD c; } v[3] = {{W * .5f, H * .1f, 0, 1, 0xffff0000}, {W * .9f, H * .9f, 0, 1, 0xff00ff00}, {W * .1f, H * .9f, 0, 1, 0xff0000ff}};
    IDirect3DVertexBuffer8 *vb; BYTE *p; OK(IDirect3DDevice8_CreateVertexBuffer(d, sizeof v, D3DUSAGE_WRITEONLY, D3DFVF_XYZRHW | D3DFVF_DIFFUSE, D3DPOOL_MANAGED, &vb)); OK(IDirect3DVertexBuffer8_Lock(vb, 0, 0, &p, 0)); memcpy(p, v, sizeof v); OK(IDirect3DVertexBuffer8_Unlock(vb));
    OK(IDirect3DDevice8_Clear(d, 0, 0, D3DCLEAR_TARGET, 0xff333333, 1, 0)); OK(IDirect3DDevice8_BeginScene(d));
    OK(IDirect3DDevice8_SetRenderState(d, D3DRS_LIGHTING, FALSE)); OK(IDirect3DDevice8_SetRenderState(d, D3DRS_CULLMODE, D3DCULL_NONE)); OK(IDirect3DDevice8_SetRenderState(d, D3DRS_ZENABLE, FALSE));
    OK(IDirect3DDevice8_SetVertexShader(d, D3DFVF_XYZRHW | D3DFVF_DIFFUSE)); OK(IDirect3DDevice8_SetStreamSource(d, 0, vb, sizeof v[0])); OK(IDirect3DDevice8_DrawPrimitive(d, D3DPT_TRIANGLELIST, 0, 1)); OK(IDirect3DDevice8_EndScene(d)); OK(IDirect3DDevice8_CopyRects(d, rt, 0, 0, back, 0));
    D3DLOCKED_RECT l; OK(IDirect3DSurface8_LockRect(back, &l, 0, D3DLOCK_READONLY)); picture("d3d8.png", l.pBits, W, H, l.Pitch, 1); triangle_is_right(l.pBits, W, H, l.Pitch, 1); IDirect3DSurface8_UnlockRect(back);
    IDirect3DVertexBuffer8_Release(vb); IDirect3DSurface8_Release(rt); IDirect3DSurface8_Release(back); IDirect3DDevice8_Release(d); IDirect3D8_Release(d8);
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
