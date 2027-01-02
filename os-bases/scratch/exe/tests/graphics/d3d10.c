// Direct3D 10 without a window: a device the way Windows Vista's games make it and 10.1's way, and the triangle read back and looked at.
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <d3d10_1.h>
#include "picture.h"
#include "shaders.h"
#define OK(x) do { HRESULT r_ = (x); MUST(SUCCEEDED(r_), "gave %#lx", (unsigned long)r_); } while (0)
typedef HRESULT (WINAPI *Make)(IDXGIAdapter *, D3D10_DRIVER_TYPE, HMODULE, UINT, UINT, ID3D10Device **);
typedef HRESULT (WINAPI *Make1)(IDXGIAdapter *, D3D10_DRIVER_TYPE, HMODULE, UINT, D3D10_FEATURE_LEVEL1, UINT, ID3D10Device1 **);

int main(void) {
    enum { W = 320, H = 240 };
    Make make = (Make)GetProcAddress(LoadLibraryA("d3d10.dll"), "D3D10CreateDevice"); Make1 make1 = (Make1)GetProcAddress(LoadLibraryA("d3d10_1.dll"), "D3D10CreateDevice1"); MUST(make && make1);
    IS(make(0, D3D10_DRIVER_TYPE_HARDWARE, 0, 0, D3D10_SDK_VERSION, 0) == S_FALSE);
    IDXGIFactory *fac; IDXGIAdapter *ad; OK(CreateDXGIFactory(&IID_IDXGIFactory, (void **)&fac)); OK(IDXGIFactory_EnumAdapters(fac, 0, &ad));
    ID3D10Device1 *d1; OK(make1(ad, D3D10_DRIVER_TYPE_HARDWARE, 0, 0, D3D10_FEATURE_LEVEL_10_1, D3D10_1_SDK_VERSION, &d1)); IS(ID3D10Device1_GetFeatureLevel(d1) == D3D10_FEATURE_LEVEL_10_1); IS(ID3D10Device1_Release(d1) == 0); IDXGIAdapter_Release(ad); IDXGIFactory_Release(fac); printf("10.1\n"); fflush(stdout);
    ID3D10Device *d; OK(make(0, D3D10_DRIVER_TYPE_HARDWARE, 0, 0, D3D10_SDK_VERSION, &d)); printf("made\n"); fflush(stdout);
    D3D10_TEXTURE2D_DESC td = {W, H, 1, 1, DXGI_FORMAT_R8G8B8A8_UNORM, {1, 0}, D3D10_USAGE_DEFAULT, D3D10_BIND_RENDER_TARGET, 0, 0}; ID3D10Texture2D *t, *back; OK(ID3D10Device_CreateTexture2D(d, &td, 0, &t));
    td.Usage = D3D10_USAGE_STAGING; td.BindFlags = 0; td.CPUAccessFlags = D3D10_CPU_ACCESS_READ; OK(ID3D10Device_CreateTexture2D(d, &td, 0, &back));
    ID3D10RenderTargetView *rt; OK(ID3D10Device_CreateRenderTargetView(d, (ID3D10Resource *)t, 0, &rt)); ID3D10VertexShader *vs; ID3D10PixelShader *ps; OK(ID3D10Device_CreateVertexShader(d, vs11, sizeof vs11, &vs)); OK(ID3D10Device_CreatePixelShader(d, ps11, sizeof ps11, &ps));
    D3D10_INPUT_ELEMENT_DESC il[] = {{"POSITION", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 0, D3D10_INPUT_PER_VERTEX_DATA, 0}, {"COLOR", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 16, D3D10_INPUT_PER_VERTEX_DATA, 0}}; ID3D10InputLayout *l; OK(ID3D10Device_CreateInputLayout(d, il, 2, vs11, sizeof vs11, &l));
    float v[3][8] = {{0, .8f, 0, 1, 1, 0, 0, 1}, {.8f, -.8f, 0, 1, 0, 1, 0, 1}, {-.8f, -.8f, 0, 1, 0, 0, 1, 1}}, white[4] = {1, 1, 1, 1}, grey[4] = {.2f, .2f, .2f, 1};
    D3D10_BUFFER_DESC bd = {sizeof v, D3D10_USAGE_DEFAULT, D3D10_BIND_VERTEX_BUFFER}; D3D10_SUBRESOURCE_DATA sd = {v}; ID3D10Buffer *vb, *cb; OK(ID3D10Device_CreateBuffer(d, &bd, &sd, &vb)); bd.ByteWidth = 16; bd.BindFlags = D3D10_BIND_CONSTANT_BUFFER; sd.pSysMem = white; OK(ID3D10Device_CreateBuffer(d, &bd, &sd, &cb));
    UINT stride = 32, zero = 0; D3D10_VIEWPORT vp = {0, 0, W, H, 0, 1};
    ID3D10Device_ClearRenderTargetView(d, rt, grey); ID3D10Device_OMSetRenderTargets(d, 1, &rt, 0); ID3D10Device_RSSetViewports(d, 1, &vp); ID3D10Device_IASetInputLayout(d, l); ID3D10Device_IASetVertexBuffers(d, 0, 1, &vb, &stride, &zero); ID3D10Device_IASetPrimitiveTopology(d, D3D10_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ID3D10Device_VSSetShader(d, vs); ID3D10Device_PSSetShader(d, ps); ID3D10Device_PSSetConstantBuffers(d, 0, 1, &cb); ID3D10Device_Draw(d, 3, 0); ID3D10Device_CopyResource(d, (ID3D10Resource *)back, (ID3D10Resource *)t);
    D3D10_MAPPED_TEXTURE2D m; OK(ID3D10Texture2D_Map(back, 0, D3D10_MAP_READ, 0, &m)); picture("d3d10.png", m.pData, W, H, m.RowPitch, 0); triangle_is_right(m.pData, W, H, m.RowPitch, 0); ID3D10Texture2D_Unmap(back, 0);
    ID3D10Buffer_Release(vb); ID3D10Buffer_Release(cb); ID3D10InputLayout_Release(l); ID3D10VertexShader_Release(vs); ID3D10PixelShader_Release(ps); ID3D10RenderTargetView_Release(rt); ID3D10Texture2D_Release(t); ID3D10Texture2D_Release(back); ID3D10Device_ClearState(d); ID3D10Device_Flush(d); ULONG left = ID3D10Device_Release(d); IS(left == 0, "%lu", left);
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
