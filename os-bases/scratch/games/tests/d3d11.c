/* A small Windows program that draws with Direct3D 11 (DXVK, through Proton) without a window, looks at what it drew and
 * saves it as a picture: d3d11.exe OUT_BMP. (Clockwise, as Direct3D draws only front sides.) A full-screen triangle whose shader paints the left half orange, the right blue. */
#define COBJMACROS
#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <stdio.h>
enum { W = 320, H = 180 };
static const char SH[] =
  "float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 2 ? 3 : -1, i == 1 ? 3 : -1, 0, 1); }\n"
  "float4 ps(float4 p : SV_Position) : SV_Target { return p.x < 160 ? float4(1, 0.4, 0, 1) : float4(0, 0.4, 1, 1); }\n";
static FILE *out; /* OUT_BMP.txt too: a program started by Proton's launcher may have no console to print to */
static int fail(const char *w, HRESULT h) { printf("d3d11: %s: 0x%08lx\n", w, (unsigned long)h); if (out) { fprintf(out, "d3d11: %s: 0x%08lx\n", w, (unsigned long)h); fclose(out); } return 1; }
#define T(w, x) do { HRESULT h_ = (x); if (FAILED(h_)) return fail(w, h_); } while (0)
int main(int argc, char **argv) {
  if (argc > 1) { char n[MAX_PATH]; snprintf(n, sizeof n, "%s.txt", argv[1]); out = fopen(n, "w"); }
  ID3D11Device *d; ID3D11DeviceContext *c; D3D_FEATURE_LEVEL fl;
  T("no Direct3D 11 device", D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION, &d, &fl, &c));
  IDXGIDevice *xd; IDXGIAdapter *xa; DXGI_ADAPTER_DESC ad; char name[128] = "?";
  if (SUCCEEDED(ID3D11Device_QueryInterface(d, &IID_IDXGIDevice, (void **)&xd)) && SUCCEEDED(IDXGIDevice_GetAdapter(xd, &xa)) && SUCCEEDED(IDXGIAdapter_GetDesc(xa, &ad)))
    WideCharToMultiByte(CP_UTF8, 0, ad.Description, -1, name, sizeof name, NULL, NULL);
  HMODULE cc = LoadLibraryA("d3dcompiler_47.dll"); pD3DCompile comp = cc ? (pD3DCompile)(void *)GetProcAddress(cc, "D3DCompile") : NULL;
  if (!comp) return fail("no d3dcompiler_47", 0);
  ID3DBlob *vb, *pb, *e; ID3D11VertexShader *vs; ID3D11PixelShader *ps;
  T("vertex shader", comp(SH, sizeof SH - 1, NULL, NULL, NULL, "vs", "vs_5_0", 0, 0, &vb, &e)); T("pixel shader", comp(SH, sizeof SH - 1, NULL, NULL, NULL, "ps", "ps_5_0", 0, 0, &pb, &e));
  T("vs", ID3D11Device_CreateVertexShader(d, ID3D10Blob_GetBufferPointer(vb), ID3D10Blob_GetBufferSize(vb), NULL, &vs));
  T("ps", ID3D11Device_CreatePixelShader(d, ID3D10Blob_GetBufferPointer(pb), ID3D10Blob_GetBufferSize(pb), NULL, &ps));
  D3D11_TEXTURE2D_DESC td = {W, H, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET, 0, 0};
  ID3D11Texture2D *t, *s; ID3D11RenderTargetView *rt;
  T("picture", ID3D11Device_CreateTexture2D(d, &td, NULL, &t)); T("target", ID3D11Device_CreateRenderTargetView(d, (ID3D11Resource *)t, NULL, &rt));
  td.Usage = D3D11_USAGE_STAGING; td.BindFlags = 0; td.CPUAccessFlags = D3D11_CPU_ACCESS_READ; T("copy", ID3D11Device_CreateTexture2D(d, &td, NULL, &s));
  D3D11_VIEWPORT vp = {0, 0, W, H, 0, 1};
  ID3D11DeviceContext_RSSetViewports(c, 1, &vp); ID3D11DeviceContext_OMSetRenderTargets(c, 1, &rt, NULL);
  ID3D11DeviceContext_IASetPrimitiveTopology(c, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
  ID3D11DeviceContext_VSSetShader(c, vs, NULL, 0); ID3D11DeviceContext_PSSetShader(c, ps, NULL, 0); ID3D11DeviceContext_Draw(c, 3, 0);
  ID3D11DeviceContext_CopyResource(c, (ID3D11Resource *)s, (ID3D11Resource *)t);
  D3D11_MAPPED_SUBRESOURCE m; T("reading it back", ID3D11DeviceContext_Map(c, (ID3D11Resource *)s, 0, D3D11_MAP_READ, 0, &m));
  const BYTE *l = (BYTE *)m.pData + m.RowPitch * (H / 2) + 40 * 4, *r = (BYTE *)m.pData + m.RowPitch * (H / 2) + 280 * 4;
  int good = l[2] == 255 && l[1] == 102 && l[0] == 0 && r[2] == 0 && r[1] == 102 && r[0] == 255;
  if (argc > 1) {
    FILE *f = fopen(argv[1], "wb");
    if (f) {
      BITMAPFILEHEADER fh = {0x4D42, sizeof fh + sizeof(BITMAPINFOHEADER) + W * H * 4, 0, 0, sizeof fh + sizeof(BITMAPINFOHEADER)};
      BITMAPINFOHEADER ih = {sizeof ih, W, -H, 1, 32, BI_RGB, W * H * 4, 0, 0, 0, 0};
      fwrite(&fh, sizeof fh, 1, f); fwrite(&ih, sizeof ih, 1, f);
      for (int y = 0; y < H; y++) fwrite((BYTE *)m.pData + m.RowPitch * y, W * 4, 1, f);
      fclose(f);
    }
  }
  char line[512]; snprintf(line, sizeof line, "d3d11: %d-bit, on %s, level %x: left %u %u %u, right %u %u %u, %s", (int)sizeof(void *) * 8, name, (unsigned)fl, l[2], l[1], l[0], r[2], r[1], r[0], good ? "as painted" : "WRONG");
  puts(line); if (out) { fprintf(out, "%s\n", line); fclose(out); }
  fflush(stdout);
  return good ? 0 : 1;
}
