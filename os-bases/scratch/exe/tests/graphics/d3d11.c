// Direct3D 11 without a window: the screens it says there are, a triangle with a vertex buffer, two shaders and a constant, read back and looked at.
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <d3d11.h>
#include <dxgi1_2.h>
#include <d3dcompiler.h>
#include "picture.h"
#define OK(x) do { HRESULT r_ = (x); MUST(SUCCEEDED(r_), "gave %#lx", (unsigned long)r_); } while (0)

// Its shaders from their text, as most games do: with a d3dcompiler_47.dll beside them.
static ID3DBlob *shader(const char *what, const char *how) {
    static char t[4096]; FILE *f = fopen("triangle.hlsl", "rb"); MUST(f); size_t n = fread(t, 1, sizeof t, f); fclose(f);
    ID3DBlob *b = 0, *said = 0; HRESULT r = D3DCompile(t, n, "triangle.hlsl", 0, 0, what, how, 0, 0, &b, &said);
    MUST(SUCCEEDED(r), "%#lx %s", (unsigned long)r, said ? (char *)ID3D10Blob_GetBufferPointer(said) : ""); printf("%s: %u bytes\n", how, (unsigned)ID3D10Blob_GetBufferSize(b)); fflush(stdout); return b;
}

int main(void) {
    enum { W = 320, H = 240 };
    IDXGIFactory1 *fac; OK(CreateDXGIFactory1(&IID_IDXGIFactory1, (void **)&fac));
    IDXGIAdapter1 *ad; OK(IDXGIFactory1_EnumAdapters1(fac, 0, &ad));
    DXGI_ADAPTER_DESC1 desc; OK(IDXGIAdapter1_GetDesc1(ad, &desc)); printf("on %ls, %llu MB\n", desc.Description, (unsigned long long)desc.DedicatedVideoMemory >> 20);
    IDXGIOutput *o; OK(IDXGIAdapter1_EnumOutputs(ad, 0, &o));
    DXGI_OUTPUT_DESC od; OK(IDXGIOutput_GetDesc(o, &od)); IS(!wcscmp(od.DeviceName, L"\\\\.\\DISPLAY1"), "%ls", od.DeviceName); IS(od.AttachedToDesktop && od.Monitor);
    UINT n = 0; OK(IDXGIOutput_GetDisplayModeList(o, DXGI_FORMAT_R8G8B8A8_UNORM, 0, &n, 0)); IS(n >= 1); printf("screen %ldx%ld, %u sizes\n", od.DesktopCoordinates.right - od.DesktopCoordinates.left, od.DesktopCoordinates.bottom - od.DesktopCoordinates.top, n);
    ID3D11Device *d; ID3D11DeviceContext *c; D3D_FEATURE_LEVEL want[] = {D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0}, got;
    OK(D3D11CreateDevice((IDXGIAdapter *)ad, D3D_DRIVER_TYPE_UNKNOWN, 0, 0, want, 3, D3D11_SDK_VERSION, &d, &got, &c)); printf("Direct3D %x\n", got); IS(got >= D3D_FEATURE_LEVEL_11_0);

    D3D11_TEXTURE2D_DESC td = {W, H, 1, 1, DXGI_FORMAT_R8G8B8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET, 0, 0}; ID3D11Texture2D *t, *back; OK(ID3D11Device_CreateTexture2D(d, &td, 0, &t));
    td.Usage = D3D11_USAGE_STAGING; td.BindFlags = 0; td.CPUAccessFlags = D3D11_CPU_ACCESS_READ; OK(ID3D11Device_CreateTexture2D(d, &td, 0, &back));
    ID3D11RenderTargetView *rt; OK(ID3D11Device_CreateRenderTargetView(d, (ID3D11Resource *)t, 0, &rt));
    ID3DBlob *vb_ = shader("vs", "vs_4_0"), *pb_ = shader("ps", "ps_4_0"); void *vs11 = ID3D10Blob_GetBufferPointer(vb_), *ps11 = ID3D10Blob_GetBufferPointer(pb_); SIZE_T vn = ID3D10Blob_GetBufferSize(vb_), pn = ID3D10Blob_GetBufferSize(pb_);
    ID3D11VertexShader *vs; ID3D11PixelShader *ps; OK(ID3D11Device_CreateVertexShader(d, vs11, vn, 0, &vs)); OK(ID3D11Device_CreatePixelShader(d, ps11, pn, 0, &ps));
    D3D11_INPUT_ELEMENT_DESC il[] = {{"POSITION", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 0, D3D11_INPUT_PER_VERTEX_DATA, 0}, {"COLOR", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 8, D3D11_INPUT_PER_VERTEX_DATA, 0}}; ID3D11InputLayout *l; OK(ID3D11Device_CreateInputLayout(d, il, 2, vs11, vn, &l));
    float v[3][6] = {{0, .8f, 1, 0, 0, 1}, {.8f, -.8f, 0, 1, 0, 1}, {-.8f, -.8f, 0, 0, 1, 1}}, black[4] = {0}, white[4] = {1, 1, 1, 1}, grey[4] = {.2f, .2f, .2f, 1};
    D3D11_BUFFER_DESC bd = {sizeof v, D3D11_USAGE_DEFAULT, D3D11_BIND_VERTEX_BUFFER}; D3D11_SUBRESOURCE_DATA sd = {v}; ID3D11Buffer *vb, *cb; OK(ID3D11Device_CreateBuffer(d, &bd, &sd, &vb));
    bd.ByteWidth = 16; bd.BindFlags = D3D11_BIND_CONSTANT_BUFFER; sd.pSysMem = black; OK(ID3D11Device_CreateBuffer(d, &bd, &sd, &cb));
    UINT stride = 24, zero = 0; D3D11_VIEWPORT vp = {0, 0, W, H, 0, 1};
    ID3D11DeviceContext_UpdateSubresource(c, (ID3D11Resource *)cb, 0, 0, white, 0, 0);
    ID3D11DeviceContext_ClearRenderTargetView(c, rt, grey); ID3D11DeviceContext_OMSetRenderTargets(c, 1, &rt, 0); ID3D11DeviceContext_RSSetViewports(c, 1, &vp);
    ID3D11DeviceContext_IASetInputLayout(c, l); ID3D11DeviceContext_IASetVertexBuffers(c, 0, 1, &vb, &stride, &zero); ID3D11DeviceContext_IASetPrimitiveTopology(c, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ID3D11DeviceContext_VSSetShader(c, vs, 0, 0); ID3D11DeviceContext_PSSetShader(c, ps, 0, 0); ID3D11DeviceContext_PSSetConstantBuffers(c, 0, 1, &cb); ID3D11DeviceContext_Draw(c, 3, 0);
    ID3D11DeviceContext_CopyResource(c, (ID3D11Resource *)back, (ID3D11Resource *)t);
    D3D11_MAPPED_SUBRESOURCE m; OK(ID3D11DeviceContext_Map(c, (ID3D11Resource *)back, 0, D3D11_MAP_READ, 0, &m));
    picture("d3d11.png", m.pData, W, H, m.RowPitch, 0); triangle_is_right(m.pData, W, H, m.RowPitch, 0);
    ID3D11DeviceContext_Unmap(c, (ID3D11Resource *)back, 0);
    ID3D11Buffer_Release(vb); ID3D11Buffer_Release(cb); ID3D11InputLayout_Release(l); ID3D11VertexShader_Release(vs); ID3D11PixelShader_Release(ps); ID3D11RenderTargetView_Release(rt); ID3D11Texture2D_Release(t); ID3D11Texture2D_Release(back);
    ID3D11DeviceContext_ClearState(c); ID3D11DeviceContext_Flush(c); ID3D11DeviceContext_Release(c); ULONG left = ID3D11Device_Release(d); IS(left == 0, "%lu", left); IDXGIOutput_Release(o); IDXGIAdapter1_Release(ad); IDXGIFactory1_Release(fac);
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
