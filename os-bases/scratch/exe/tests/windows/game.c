// A game in a window: "d3d11" draws in the whole of it, "gl" in a part of it with a button beside. What's seen is looked at from outside (use.py).
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <d3d11.h>
#include <GL/gl.h>
#include "../graphics/picture.h"
#include "shaders.h"
#define OK(x) do { HRESULT r_ = (x); MUST(SUCCEEDED(r_), "gave %#lx", (unsigned long)r_); } while (0)

static int over, grew, gl; static HWND win, part, button;
static IDXGISwapChain *sc; static ID3D11Device *d; static ID3D11DeviceContext *c; static ID3D11RenderTargetView *rt; static D3D11_VIEWPORT vp;

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_SIZE: if (h == win) { grew = 1; printf("size %d %d\n", LOWORD(l), HIWORD(l)); fflush(stdout); if (gl && part) { MoveWindow(part, 20, 20, LOWORD(l) - 160, HIWORD(l) - 40, TRUE); MoveWindow(button, LOWORD(l) - 120, 20, 100, 30, TRUE); } } return 0;
    case WM_LBUTTONDOWN: printf("press %d %d in %s\n", LOWORD(l), HIWORD(l), h == win ? "it" : "its part"); fflush(stdout); return 0;
    case WM_CHAR: printf("char %d\n", (int)w); fflush(stdout); return 0;
    case WM_COMMAND: printf("command %d\n", LOWORD(w)); fflush(stdout); if (LOWORD(w) == 9) DestroyWindow(h); return 0;
    case WM_DESTROY: if (h == win) { over = 1; } return 0;
    }
    return DefWindowProcW(h, m, w, l);
}
static void target(void) {
    ID3D11Texture2D *t; D3D11_TEXTURE2D_DESC td; OK(IDXGISwapChain_GetBuffer(sc, 0, &IID_ID3D11Texture2D, (void **)&t)); ID3D11Texture2D_GetDesc(t, &td);
    RECT r; GetClientRect(win, &r); IS(td.Width == r.right && td.Height == r.bottom, "%u x %u in %ld x %ld", td.Width, td.Height, r.right, r.bottom);
    OK(ID3D11Device_CreateRenderTargetView(d, (ID3D11Resource *)t, 0, &rt)); ID3D11Texture2D_Release(t); vp = (D3D11_VIEWPORT){0, 0, td.Width, td.Height, 0, 1};
}
static int turn(void) { MSG m; while (PeekMessageW(&m, 0, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageW(&m); } return !over; }

static void direct3d(void) {
    DXGI_SWAP_CHAIN_DESC s = {{0, 0, {60, 1}, DXGI_FORMAT_R8G8B8A8_UNORM}, {1, 0}, DXGI_USAGE_RENDER_TARGET_OUTPUT, 2, win, TRUE, DXGI_SWAP_EFFECT_DISCARD}; D3D_FEATURE_LEVEL want = D3D_FEATURE_LEVEL_11_0;
    OK(D3D11CreateDeviceAndSwapChain(0, D3D_DRIVER_TYPE_HARDWARE, 0, 0, &want, 1, D3D11_SDK_VERSION, &s, &sc, &d, 0, &c)); target(); grew = 0;
    ID3D11VertexShader *vs; ID3D11PixelShader *ps; OK(ID3D11Device_CreateVertexShader(d, vs11, sizeof vs11, 0, &vs)); OK(ID3D11Device_CreatePixelShader(d, ps11, sizeof ps11, 0, &ps));
    D3D11_INPUT_ELEMENT_DESC il[] = {{"POSITION", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 0, D3D11_INPUT_PER_VERTEX_DATA, 0}, {"COLOR", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 16, D3D11_INPUT_PER_VERTEX_DATA, 0}};
    ID3D11InputLayout *l; OK(ID3D11Device_CreateInputLayout(d, il, 2, vs11, sizeof vs11, &l));
    float v[3][8] = {{0, .8f, 0, 1, 1, 0, 0, 1}, {.8f, -.8f, 0, 1, 0, 1, 0, 1}, {-.8f, -.8f, 0, 1, 0, 0, 1, 1}}, white[4] = {1, 1, 1, 1}, grey[4] = {.2f, .2f, .2f, 0} /* (see-through, which Windows doesn't care about) */;
    D3D11_BUFFER_DESC bd = {sizeof v, D3D11_USAGE_DEFAULT, D3D11_BIND_VERTEX_BUFFER}; D3D11_SUBRESOURCE_DATA sd = {v}; ID3D11Buffer *vb, *cb; OK(ID3D11Device_CreateBuffer(d, &bd, &sd, &vb));
    bd.ByteWidth = 16; bd.BindFlags = D3D11_BIND_CONSTANT_BUFFER; sd.pSysMem = white; OK(ID3D11Device_CreateBuffer(d, &bd, &sd, &cb));
    UINT stride = 32, zero = 0, n = 0;
    while (turn()) {
        if (grew) { grew = 0; ID3D11DeviceContext_OMSetRenderTargets(c, 0, 0, 0); ID3D11RenderTargetView_Release(rt); OK(IDXGISwapChain_ResizeBuffers(sc, 0, 0, 0, DXGI_FORMAT_UNKNOWN, 0)); target(); }
        ID3D11DeviceContext_ClearRenderTargetView(c, rt, grey); ID3D11DeviceContext_OMSetRenderTargets(c, 1, &rt, 0); ID3D11DeviceContext_RSSetViewports(c, 1, &vp);
        ID3D11DeviceContext_IASetInputLayout(c, l); ID3D11DeviceContext_IASetVertexBuffers(c, 0, 1, &vb, &stride, &zero); ID3D11DeviceContext_IASetPrimitiveTopology(c, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        ID3D11DeviceContext_VSSetShader(c, vs, 0, 0); ID3D11DeviceContext_PSSetShader(c, ps, 0, 0); ID3D11DeviceContext_PSSetConstantBuffers(c, 0, 1, &cb); ID3D11DeviceContext_Draw(c, 3, 0);
        OK(IDXGISwapChain_Present(sc, 1, 0)); if (++n == 10) { printf("drawing\n"); fflush(stdout); }
    }
    // (the window is gone first, as in most games)
    ID3D11DeviceContext_ClearState(c); ID3D11RenderTargetView_Release(rt); ID3D11Buffer_Release(vb); ID3D11Buffer_Release(cb); ID3D11InputLayout_Release(l); ID3D11VertexShader_Release(vs); ID3D11PixelShader_Release(ps);
    IDXGISwapChain_Release(sc); ID3D11DeviceContext_Release(c); ID3D11Device_Release(d);
}
static void opengl(void) {
    PIXELFORMATDESCRIPTOR f = {sizeof f, 1, PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER, PFD_TYPE_RGBA, 32}; f.cDepthBits = 24;
    HDC dc = GetDC(part); int k = ChoosePixelFormat(dc, &f), n = 0; MUST(k > 0 && SetPixelFormat(dc, k, &f)); HGLRC g = wglCreateContext(dc); MUST(g && wglMakeCurrent(dc, g)); printf("on %s\n", glGetString(GL_RENDERER));
    while (turn()) {
        RECT r; GetClientRect(part, &r); glViewport(0, 0, r.right, r.bottom); glClearColor(.2f, .2f, .2f, 0); glClear(GL_COLOR_BUFFER_BIT);
        glBegin(GL_TRIANGLES); glColor3f(1, 0, 0); glVertex2f(0, .8f); glColor3f(0, 1, 0); glVertex2f(.8f, -.8f); glColor3f(0, 0, 1); glVertex2f(-.8f, -.8f); glEnd();
        IS(SwapBuffers(dc)); if (++n == 10) { printf("drawing\n"); fflush(stdout); }
    }
    wglMakeCurrent(0, 0); wglDeleteContext(g);
}
int main(int n, char **a) {
    gl = n > 1 && !strcmp(a[1], "gl");
    WNDCLASSW k = {CS_OWNDC, proc, 0, 0, GetModuleHandleW(0), 0, LoadCursor(0, IDC_ARROW), (HBRUSH)(COLOR_BTNFACE + 1), 0, L"Game"}; MUST(RegisterClassW(&k));
    HMENU m = CreateMenu(), f = CreatePopupMenu(); AppendMenuW(f, MF_STRING, 8, L"&New game\tCtrl+N"); AppendMenuW(f, MF_SEPARATOR, 0, 0); AppendMenuW(f, MF_STRING, 9, L"E&xit"); AppendMenuW(m, MF_POPUP, (UINT_PTR)f, L"&Game");
    RECT r = {0, 0, 640, 400}; AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, TRUE);
    win = CreateWindowW(L"Game", gl ? L"A game with OpenGL" : L"A game with Direct3D", WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, 0, r.right - r.left, r.bottom - r.top, 0, m, 0, 0); MUST(win);
    if (gl) { GetClientRect(win, &r); part = CreateWindowW(L"Game", 0, WS_CHILD | WS_VISIBLE, 20, 20, r.right - 160, r.bottom - 40, win, 0, 0, 0); button = CreateWindowW(L"BUTTON", L"Pause", WS_CHILD | WS_VISIBLE, r.right - 120, 20, 100, 30, win, (HMENU)7, 0, 0); MUST(part && button); }
    ShowWindow(win, SW_SHOW); UpdateWindow(win);
    if (gl) opengl(); else direct3d();
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
