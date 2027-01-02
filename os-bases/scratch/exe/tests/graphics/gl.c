// OpenGL as a Windows program uses it: how games of 1998 drew, and with its own shaders, each into what would be shown, read back and looked at.
#include <windows.h>
#include <GL/gl.h>
#include <GL/glext.h>
#include <GL/wglext.h>
#include "picture.h"
enum { W = 640, H = 480 };
#define ASKED(t, n) t n = (t)wglGetProcAddress(#n); MUST(n)
static int heard;
static void APIENTRY said(GLenum from, GLenum kind, GLuint id, GLenum how, GLsizei n, const GLchar *t, const void *u) { if (id == 4711) { heard++; IS(u == &heard && from == GL_DEBUG_SOURCE_APPLICATION && !strcmp(t, "hello back"), "%s", t); } }
static void look(const char *name) {
    static unsigned char p[W * H * 4]; glPixelStorei(GL_PACK_ALIGNMENT, 1); glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, p); IS(!glGetError());
    // (OpenGL begins at the bottom)
    picture(name, p + (H - 1) * W * 4, W, H, -W * 4, 0); triangle_is_right(p + (H - 1) * W * 4, W, H, -W * 4, 0);
}
int main(void) {
    HDC dc = (HDC)0x4321; PIXELFORMATDESCRIPTOR d = {sizeof d, 1, PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER, PFD_TYPE_RGBA, 32}; d.cDepthBits = 24;
    IS(!wglCreateContext(dc)); int f = ChoosePixelFormat(dc, &d); MUST(f > 0); MUST(SetPixelFormat(dc, f, &d)); IS(GetPixelFormat(dc) == f); memset(&d, 0, sizeof d); IS(DescribePixelFormat(dc, f, sizeof d, &d) >= 1); IS(d.cDepthBits >= 24 && d.cRedBits == 8 && d.dwFlags & PFD_SUPPORT_OPENGL);
    HGLRC c = wglCreateContext(dc); MUST(c); MUST(wglMakeCurrent(dc, c)); IS(wglGetCurrentContext() == c && wglGetCurrentDC() == dc);
    printf("on %s, OpenGL %s\n", glGetString(GL_RENDERER), glGetString(GL_VERSION));
    glViewport(0, 0, W, H); glClearColor(.2f, .2f, .2f, 1); glClear(GL_COLOR_BUFFER_BIT); glBegin(GL_TRIANGLES); glColor3f(1, 0, 0); glVertex2d(0, .8); glColor3ub(0, 255, 0); glVertex2f(.8f, -.8f); glColor4d(0, 0, 1, 1); glVertex3f(-.8f, -.8f, 0); glEnd(); look("opengl.png"); MUST(SwapBuffers(dc));
    IS(!wglGetProcAddress("glBegin")); IS(!wglGetProcAddress("glNothingAtAll"));
    ASKED(PFNWGLGETEXTENSIONSSTRINGARBPROC, wglGetExtensionsStringARB); IS(strstr(wglGetExtensionsStringARB(dc), "WGL_ARB_create_context")); ASKED(PFNWGLCHOOSEPIXELFORMATARBPROC, wglChoosePixelFormatARB); ASKED(PFNWGLCREATECONTEXTATTRIBSARBPROC, wglCreateContextAttribsARB); ASKED(PFNWGLSWAPINTERVALEXTPROC, wglSwapIntervalEXT); IS(wglSwapIntervalEXT(0));
    int want[] = {WGL_DRAW_TO_WINDOW_ARB, 1, WGL_SUPPORT_OPENGL_ARB, 1, WGL_DEPTH_BITS_ARB, 24, WGL_SAMPLE_BUFFERS_ARB, 1, WGL_SAMPLES_ARB, 4, 0}, got = 0; UINT n = 0; MUST(wglChoosePixelFormatARB(dc, want, 0, 1, &got, &n)); IS(n == 1 && got > f, "%u %d", n, got);
    int how[] = {WGL_CONTEXT_MAJOR_VERSION_ARB, 3, WGL_CONTEXT_MINOR_VERSION_ARB, 3, WGL_CONTEXT_PROFILE_MASK_ARB, WGL_CONTEXT_CORE_PROFILE_BIT_ARB, WGL_CONTEXT_FLAGS_ARB, WGL_CONTEXT_DEBUG_BIT_ARB, 0}; HGLRC k = wglCreateContextAttribsARB(dc, 0, how); MUST(k); MUST(wglMakeCurrent(dc, k)); IS(wglDeleteContext(c)); IS(wglGetCurrentContext() == k);
    ASKED(PFNGLDEBUGMESSAGECALLBACKPROC, glDebugMessageCallback); ASKED(PFNGLDEBUGMESSAGEINSERTPROC, glDebugMessageInsert); glEnable(GL_DEBUG_OUTPUT_SYNCHRONOUS); glDebugMessageCallback(said, &heard); glDebugMessageInsert(GL_DEBUG_SOURCE_APPLICATION, GL_DEBUG_TYPE_OTHER, 4711, GL_DEBUG_SEVERITY_HIGH, -1, "hello back"); IS(heard == 1, "%d", heard); glDebugMessageCallback(0, 0);
    ASKED(PFNGLCREATESHADERPROC, glCreateShader); ASKED(PFNGLSHADERSOURCEPROC, glShaderSource); ASKED(PFNGLCOMPILESHADERPROC, glCompileShader); ASKED(PFNGLCREATEPROGRAMPROC, glCreateProgram); ASKED(PFNGLATTACHSHADERPROC, glAttachShader); ASKED(PFNGLLINKPROGRAMPROC, glLinkProgram); ASKED(PFNGLGETPROGRAMIVPROC, glGetProgramiv); ASKED(PFNGLUSEPROGRAMPROC, glUseProgram); ASKED(PFNGLGENVERTEXARRAYSPROC, glGenVertexArrays); ASKED(PFNGLBINDVERTEXARRAYPROC, glBindVertexArray);
    ASKED(PFNGLGENBUFFERSPROC, glGenBuffers); ASKED(PFNGLBINDBUFFERPROC, glBindBuffer); ASKED(PFNGLBUFFERDATAPROC, glBufferData); ASKED(PFNGLVERTEXATTRIBPOINTERPROC, glVertexAttribPointer); ASKED(PFNGLENABLEVERTEXATTRIBARRAYPROC, glEnableVertexAttribArray); ASKED(PFNGLGETUNIFORMLOCATIONPROC, glGetUniformLocation); ASKED(PFNGLUNIFORM4FPROC, glUniform4f);
    const char *vs = "#version 330\nlayout(location=0) in vec2 at; layout(location=1) in vec3 c; out vec3 color; void main() { gl_Position = vec4(at, 0, 1); color = c; }", *fs = "#version 330\nin vec3 color; uniform vec4 tint; out vec4 o; void main() { o = vec4(color, 1) * tint; }";
    GLuint p = glCreateProgram(), s; s = glCreateShader(GL_VERTEX_SHADER); glShaderSource(s, 1, &vs, 0); glCompileShader(s); glAttachShader(p, s); s = glCreateShader(GL_FRAGMENT_SHADER); glShaderSource(s, 1, &fs, 0); glCompileShader(s); glAttachShader(p, s); glLinkProgram(p); GLint ok = 0; glGetProgramiv(p, GL_LINK_STATUS, &ok); MUST(ok); glUseProgram(p); glUniform4f(glGetUniformLocation(p, "tint"), 1, 1, 1, 1);
    float v[] = {0, .8f, 1, 0, 0, .8f, -.8f, 0, 1, 0, -.8f, -.8f, 0, 0, 1}; GLuint a, b; glGenVertexArrays(1, &a); glBindVertexArray(a); glGenBuffers(1, &b); glBindBuffer(GL_ARRAY_BUFFER, b); glBufferData(GL_ARRAY_BUFFER, sizeof v, v, GL_STATIC_DRAW); glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 20, 0); glVertexAttribPointer(1, 3, GL_FLOAT, GL_FALSE, 20, (void *)8); glEnableVertexAttribArray(0); glEnableVertexAttribArray(1);
    glViewport(0, 0, W, H); glClearColor(.2f, .2f, .2f, 1); glClear(GL_COLOR_BUFFER_BIT); glDrawArrays(GL_TRIANGLES, 0, 3); look("opengl-shaders.png"); MUST(SwapBuffers(dc));
    IS(wglMakeCurrent(0, 0)); IS(!wglGetCurrentContext()); IS(wglDeleteContext(k));
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
