// What goes over the network in secret, by each of Windows' own ways: with who's in order, and with who isn't. (tests/secure.py makes the servers)
#define UNICODE
#define SECURITY_WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <winhttp.h>
#include <wincrypt.h>
#include <schannel.h>
#include <security.h>
#include <stdio.h>
#include <stdlib.h>
#include <urlmon.h>
// (wininet.h and winhttp.h can't both be read: what's needed of it is said here)
WINAPI HINTERNET InternetOpenA(const char *, DWORD, const char *, const char *, DWORD); WINAPI HINTERNET InternetOpenUrlA(HINTERNET, const char *, const char *, DWORD, DWORD, DWORD_PTR); WINAPI BOOL InternetReadFile(HINTERNET, void *, DWORD, DWORD *); WINAPI BOOL InternetCloseHandle(HINTERNET);
WINAPI HINTERNET InternetConnectA(HINTERNET, const char *, WORD, const char *, const char *, DWORD, DWORD, DWORD_PTR); WINAPI HINTERNET HttpOpenRequestA(HINTERNET, const char *, const char *, const char *, const char *, const char **, DWORD, DWORD_PTR); WINAPI BOOL HttpSendRequestA(HINTERNET, const char *, DWORD, void *, DWORD);
WINAPI BOOL HttpQueryInfoA(HINTERNET, DWORD, void *, DWORD *, DWORD *); WINAPI BOOL InternetSetOptionA(HINTERNET, DWORD, void *, DWORD); WINAPI BOOL InternetQueryOptionA(HINTERNET, DWORD, void *, DWORD *); WINAPI void *InternetSetStatusCallbackA(HINTERNET, void *); WINAPI BOOL InternetCombineUrlA(const char *, const char *, char *, DWORD *, DWORD);

#ifndef WINHTTP_OPTION_DECOMPRESSION
#define WINHTTP_OPTION_DECOMPRESSION 118
#endif
#ifndef WINHTTP_DECOMPRESSION_FLAG_ALL
#define WINHTTP_DECOMPRESSION_FLAG_ALL 3
#endif
#ifndef WINHTTP_CALLBACK_STATUS_FLAG_CERT_WRONG_USAGE
#define WINHTTP_CALLBACK_STATUS_FLAG_CERT_WRONG_USAGE 0x40
#endif
#ifndef INET_E_INVALID_CERTIFICATE
#define INET_E_INVALID_CERTIFICATE ((HRESULT)0x800C0019)
#endif

static int wrong;
#define CHECK(x) do { SetLastError(0); if (!(x)) { wrong++; printf("line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
#define SAME(a, b) do { if (strcmp(a, b)) { wrong++; printf("line %d: \"%s\" and not \"%s\"\n", __LINE__, a, b); } } while (0)
static int port(const char *n) { char b[40]; sprintf(b, "PORT_%s", n); const char *p = getenv(b); if (!p) { printf("%s isn't there\n", b); exit(2); } return atoi(p); }

// ---- winhttp
static char got[3000000]; static DWORD had;
static DWORD whole(HINTERNET r) { had = 0; for (;;) { DWORD n = 0; if (!WinHttpReadData(r, got + had, sizeof got - 1 - had, &n)) return GetLastError(); if (!n) break; had += n; } got[had] = 0; return 0; }
static DWORD ask(HINTERNET s, const char *to, const WCHAR *path, DWORD overlook, DWORD *status) {
    HINTERNET c = WinHttpConnect(s, L"localhost", port(to), 0), r = WinHttpOpenRequest(c, L"GET", path, 0, 0, 0, strcmp(to, "PLAIN") ? WINHTTP_FLAG_SECURE : 0); DWORD e = 0, n = 4; *status = 0; had = 0; got[0] = 0;
    if (overlook) WinHttpSetOption(r, WINHTTP_OPTION_SECURITY_FLAGS, &overlook, 4);
    if (!WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) || !WinHttpReceiveResponse(r, 0)) e = GetLastError(); else { WinHttpQueryHeaders(r, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, 0, status, &n, 0); e = whole(r); }
    WinHttpCloseHandle(r); WinHttpCloseHandle(c); return e;
}
static int counted(void) { if (had != 2400000) return 0; for (int i = 0; i < 300000; i += 777) if (atoi(got + i * 8) != i) return 0; return 1; }
static DWORD flags_seen, later_seen; static HANDLE later_bell; static DWORD later_n, later_e;
static void CALLBACK seen(HINTERNET h, DWORD_PTR with, DWORD what, void *at, DWORD n) { if (what == WINHTTP_CALLBACK_STATUS_SECURE_FAILURE) flags_seen = *(DWORD *)at; }
static void CALLBACK later(HINTERNET h, DWORD_PTR with, DWORD what, void *at, DWORD n) {
    if (with != 77) return; later_seen |= what;
    if (what == WINHTTP_CALLBACK_STATUS_READ_COMPLETE) later_n = n; if (what == WINHTTP_CALLBACK_STATUS_REQUEST_ERROR) later_e = ((WINHTTP_ASYNC_RESULT *)at)->dwError;
    if (what & (WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE | WINHTTP_CALLBACK_STATUS_READ_COMPLETE | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING)) SetEvent(later_bell);
}
static void by_winhttp(void) {
    HINTERNET s = WinHttpOpen(L"test/1", WINHTTP_ACCESS_TYPE_NO_PROXY, 0, 0, 0); DWORD c, n; CHECK(s);
    CHECK(ask(s, "GOOD", L"/hello", 0, &c) == 0 && c == 200); SAME(got, "hello from here\n");
    CHECK(ask(s, "GOOD12", L"/hello", 0, &c) == 0 && c == 200); SAME(got, "hello from here\n");
    CHECK(ask(s, "GOOD", L"/big", 0, &c) == 0 && counted()); CHECK(ask(s, "GOOD12", L"/big", 0, &c) == 0 && counted()); CHECK(ask(s, "GOOD", L"/moved", 0, &c) == 0 && c == 200); SAME(got, "hello from here\n");
    CHECK(ask(s, "GOOD", L"/no", 0, &c) == 0 && c == 404); CHECK(ask(s, "GOOD", L"/cut", 0, &c) == ERROR_WINHTTP_CONNECTION_ERROR); CHECK(ask(s, "GOOD", L"/round", 0, &c) == ERROR_WINHTTP_REDIRECT_FAILED);
    CHECK(ask(s, "GOOD", L"/to-plain", 0, &c) == 0 && c == 302); CHECK(ask(s, "PLAIN", L"/hello", 0, &c) == 0 && c == 200);
    CHECK(ask(s, "GOOD", L"/set", 0, &c) == 0 && ask(s, "GOOD", L"/get", 0, &c) == 0); SAME(got, "taste=good");
    // those who aren't in order: refused, and why is said
    WinHttpSetStatusCallback(s, seen, WINHTTP_CALLBACK_FLAG_SECURE_FAILURE, 0);
    struct { const char *who; DWORD why, overlook; } bad[] = {{"OLD", WINHTTP_CALLBACK_STATUS_FLAG_CERT_DATE_INVALID, SECURITY_FLAG_IGNORE_CERT_DATE_INVALID}, {"ELSEWHERE", WINHTTP_CALLBACK_STATUS_FLAG_CERT_CN_INVALID, SECURITY_FLAG_IGNORE_CERT_CN_INVALID}, {"UNKNOWN", WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CA, SECURITY_FLAG_IGNORE_UNKNOWN_CA}, {"VISITOR", WINHTTP_CALLBACK_STATUS_FLAG_CERT_WRONG_USAGE, SECURITY_FLAG_IGNORE_CERT_WRONG_USAGE}};
    for (int i = 0; i < 4; i++) {
        flags_seen = 0; n = ask(s, bad[i].who, L"/hello", 0, &c); if (n != ERROR_WINHTTP_SECURE_FAILURE || flags_seen != bad[i].why || had) { wrong++; printf("%s: error %lu, %lx and not %lx\n", bad[i].who, n, flags_seen, bad[i].why); }
        // what's overlooked is only the one thing that was named
        for (int j = 0; j < 4; j++) { n = ask(s, bad[i].who, L"/hello", bad[j].overlook, &c); if (i == j ? n || c != 200 : n != ERROR_WINHTTP_SECURE_FAILURE) { wrong++; printf("%s with %lx: error %lu, %lu\n", bad[i].who, bad[j].overlook, n, c); } }
    }
    // taken back: only who asks is told
    CHECK(ask(s, "REVOKED", L"/hello", 0, &c) == 0);
    HINTERNET k = WinHttpConnect(s, L"localhost", port("REVOKED"), 0), r = WinHttpOpenRequest(k, L"GET", L"/hello", 0, 0, 0, WINHTTP_FLAG_SECURE); n = WINHTTP_ENABLE_SSL_REVOCATION; CHECK(WinHttpSetOption(r, WINHTTP_OPTION_ENABLE_FEATURE, &n, 4)); flags_seen = 0; CHECK(!WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) && GetLastError() == ERROR_WINHTTP_SECURE_FAILURE && flags_seen == WINHTTP_CALLBACK_STATUS_FLAG_CERT_REVOKED); WinHttpCloseHandle(r); WinHttpCloseHandle(k);
    k = WinHttpConnect(s, L"localhost", port("LISTED"), 0); r = WinHttpOpenRequest(k, L"GET", L"/hello", 0, 0, 0, WINHTTP_FLAG_SECURE); CHECK(WinHttpSetOption(r, WINHTTP_OPTION_ENABLE_FEATURE, &n, 4)); CHECK(WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) && WinHttpReceiveResponse(r, 0)); WinHttpCloseHandle(r); WinHttpCloseHandle(k);
    // one where it can't be known isn't taken for a good one
    k = WinHttpConnect(s, L"localhost", port("GOOD"), 0); r = WinHttpOpenRequest(k, L"GET", L"/hello", 0, 0, 0, WINHTTP_FLAG_SECURE); CHECK(WinHttpSetOption(r, WINHTTP_OPTION_ENABLE_FEATURE, &n, 4)); CHECK(!WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) && flags_seen == WINHTTP_CALLBACK_STATUS_FLAG_CERT_REV_FAILED); WinHttpCloseHandle(r);
    // something given along, in two pieces; headers; what's packed
    r = WinHttpOpenRequest(k, L"POST", L"/echo", 0, 0, 0, WINHTTP_FLAG_SECURE); CHECK(WinHttpSendRequest(r, L"X-Mine: yes\r\nContent-Type: a/b", -1, "one ", 4, 7, 0) && WinHttpWriteData(r, "two", 3, &n) && n == 3 && WinHttpReceiveResponse(r, 0) && !whole(r)); SAME(got, "a/b yes one two");
    WCHAR t[200]; n = sizeof t; CHECK(WinHttpQueryHeaders(r, WINHTTP_QUERY_CONTENT_LENGTH, 0, t, &n, 0) && !wcscmp(t, L"15") && n == 4); n = 2; CHECK(!WinHttpQueryHeaders(r, WINHTTP_QUERY_CONTENT_LENGTH, 0, t, &n, 0) && GetLastError() == ERROR_INSUFFICIENT_BUFFER && n == 6); CHECK(!WinHttpQueryHeaders(r, WINHTTP_QUERY_ETAG, 0, t, &n, 0) && GetLastError() == ERROR_WINHTTP_HEADER_NOT_FOUND); WinHttpCloseHandle(r);
    r = WinHttpOpenRequest(k, L"GET", L"/hello", 0, 0, 0, WINHTTP_FLAG_SECURE); CHECK(WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) && WinHttpReceiveResponse(r, 0)); DWORD at = 0; n = sizeof t; CHECK(WinHttpQueryHeaders(r, WINHTTP_QUERY_CUSTOM, L"x-two", t, &n, &at) && !wcscmp(t, L"a") && at == 1); n = sizeof t; CHECK(WinHttpQueryHeaders(r, WINHTTP_QUERY_CUSTOM, L"x-two", t, &n, &at) && !wcscmp(t, L"b")); n = sizeof t; CHECK(!WinHttpQueryHeaders(r, WINHTTP_QUERY_CUSTOM, L"x-two", t, &n, &at));
    SYSTEMTIME st; n = sizeof st; CHECK(WinHttpQueryHeaders(r, WINHTTP_QUERY_LAST_MODIFIED | WINHTTP_QUERY_FLAG_SYSTEMTIME, 0, &st, &n, 0) && st.wYear == 1994 && st.wMonth == 11 && st.wDay == 6 && st.wSecond == 37 && st.wDayOfWeek == 0);
    PCCERT_CONTEXT cert = 0; n = sizeof cert; CHECK(WinHttpQueryOption(r, WINHTTP_OPTION_SERVER_CERT_CONTEXT, &cert, &n) && cert); char who[100]; if (cert) { CHECK(CertGetNameStringA(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, 0, who, 100) == 5); SAME(who, "good"); CertFreeCertificateContext(cert); } CHECK(WinHttpQueryDataAvailable(r, &n) && n == 16); WinHttpCloseHandle(r);
    r = WinHttpOpenRequest(k, L"GET", L"/packed", 0, 0, 0, WINHTTP_FLAG_SECURE); n = WINHTTP_DECOMPRESSION_FLAG_ALL; CHECK(WinHttpSetOption(r, WINHTTP_OPTION_DECOMPRESSION, &n, 4) && WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) && WinHttpReceiveResponse(r, 0) && !whole(r) && counted()); WinHttpCloseHandle(r);
    r = WinHttpOpenRequest(k, L"GET", L"/who", 0, 0, 0, WINHTTP_FLAG_SECURE); CHECK(WinHttpSetCredentials(r, WINHTTP_AUTH_TARGET_SERVER, WINHTTP_AUTH_SCHEME_BASIC, L"me", L"secret", 0) && WinHttpSendRequest(r, 0, 0, 0, 0, 0, 0) && WinHttpReceiveResponse(r, 0) && !whole(r)); SAME(got, "you"); WinHttpCloseHandle(r); WinHttpCloseHandle(k);
    WinHttpCloseHandle(s);
    // and without waiting
    later_bell = CreateEvent(0, FALSE, FALSE, 0); s = WinHttpOpen(L"test/2", WINHTTP_ACCESS_TYPE_NO_PROXY, 0, 0, WINHTTP_FLAG_ASYNC); WinHttpSetStatusCallback(s, later, WINHTTP_CALLBACK_FLAG_ALL_NOTIFICATIONS, 0); k = WinHttpConnect(s, L"localhost", port("GOOD"), 0); r = WinHttpOpenRequest(k, L"GET", L"/hello", 0, 0, 0, WINHTTP_FLAG_SECURE);
    CHECK(WinHttpSendRequest(r, 0, 0, 0, 0, 0, 77) && !WaitForSingleObject(later_bell, 9000)); CHECK(WinHttpReceiveResponse(r, 0) && !WaitForSingleObject(later_bell, 9000)); memset(got, 0, 50); CHECK(WinHttpReadData(r, got, 50, 0) && !WaitForSingleObject(later_bell, 9000) && later_n == 16); SAME(got, "hello from here\n"); WinHttpCloseHandle(r); CHECK(!WaitForSingleObject(later_bell, 9000) && later_seen & WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING); WinHttpCloseHandle(k);
    k = WinHttpConnect(s, L"localhost", port("UNKNOWN"), 0); r = WinHttpOpenRequest(k, L"GET", L"/hello", 0, 0, 0, WINHTTP_FLAG_SECURE); CHECK(WinHttpSendRequest(r, 0, 0, 0, 0, 0, 77) && !WaitForSingleObject(later_bell, 9000) && later_e == ERROR_WINHTTP_SECURE_FAILURE); WinHttpCloseHandle(r); WaitForSingleObject(later_bell, 9000); WinHttpCloseHandle(k); WinHttpCloseHandle(s);
    URL_COMPONENTS u = {sizeof u}; u.dwHostNameLength = u.dwUrlPathLength = u.dwExtraInfoLength = -1; const WCHAR *a = L"https://me:pw@x.org:8443/a/b?c=d"; CHECK(WinHttpCrackUrl(a, 0, 0, &u) && u.nPort == 8443 && u.nScheme == INTERNET_SCHEME_HTTPS && u.lpszHostName == a + 14 && u.dwHostNameLength == 5 && u.lpszUrlPath == a + 24 && u.dwUrlPathLength == 4 && u.dwExtraInfoLength == 4); CHECK(!WinHttpCrackUrl(L"nothing", 0, 0, &u) && GetLastError() == ERROR_WINHTTP_UNRECOGNIZED_SCHEME);
}

// ---- wininet and urlmon
static DWORD open_all(HINTERNET s, const char *to, const char *path, DWORD flags) { char u[200]; sprintf(u, "%s://localhost:%d%s", strcmp(to, "PLAIN") ? "https" : "http", port(to), path); had = 0; got[0] = 0; HINTERNET r = InternetOpenUrlA(s, u, 0, 0, flags, 0); if (!r) return GetLastError(); DWORD n; while (InternetReadFile(r, got + had, 100000, &n) && n) had += n; got[had] = 0; InternetCloseHandle(r); return 0; }
static HANDLE net_bell; static DWORD_PTR net_result;
static void CALLBACK net_later(HINTERNET h, DWORD_PTR with, DWORD what, void *at, DWORD n) { if (what == 100) { net_result = *(DWORD_PTR *)at; SetEvent(net_bell); } }
static void by_wininet(void) {
    HINTERNET s = InternetOpenA("test/3", 1, 0, 0, 0); DWORD n, c; CHECK(s); CHECK(open_all(s, "GOOD", "/hello", 0) == 0); SAME(got, "hello from here\n"); CHECK(open_all(s, "GOOD", "/big", 0) == 0 && counted()); CHECK(open_all(s, "PLAIN", "/moved", 0) == 0); SAME(got, "hello from here\n");
    CHECK(open_all(s, "OLD", "/hello", 0) == 12037 && open_all(s, "ELSEWHERE", "/hello", 0) == 12038 && open_all(s, "UNKNOWN", "/hello", 0) == 12045); CHECK(open_all(s, "OLD", "/hello", 0x2000) == 0 && open_all(s, "ELSEWHERE", "/hello", 0x1000) == 0 && open_all(s, "UNKNOWN", "/hello", 0x3000) == 12045);
    HINTERNET k = InternetConnectA(s, "localhost", port("GOOD"), "me", "secret", 3, 0, 0), r = HttpOpenRequestA(k, "POST", "/echo", 0, 0, 0, 0x800000, 0); CHECK(HttpSendRequestA(r, "Content-Type: x/y\r\n", -1, "given", 5)); CHECK(InternetReadFile(r, got, 100, &n)); got[n] = 0; SAME(got, "x/y - given"); n = 4; CHECK(HttpQueryInfoA(r, 19 | 0x20000000, &c, &n, 0) && c == 200); char b[100] = "content-length"; n = 100; CHECK(HttpQueryInfoA(r, 65535, b, &n, 0)); SAME(b, "11"); InternetCloseHandle(r);
    r = HttpOpenRequestA(k, 0, "/who", 0, 0, 0, 0x800000, 0); CHECK(HttpSendRequestA(r, 0, 0, 0, 0) && InternetReadFile(r, got, 100, &n)); got[n] = 0; SAME(got, "you"); InternetCloseHandle(r);
    // (somebody asks the person, overlooks it, and tries once more with the same one)
    HINTERNET k2 = InternetConnectA(s, "localhost", port("UNKNOWN"), 0, 0, 3, 0, 0); r = HttpOpenRequestA(k2, 0, "/hello", 0, 0, 0, 0x800000, 0); CHECK(!HttpSendRequestA(r, 0, 0, 0, 0) && GetLastError() == 12045); n = 4; CHECK(InternetQueryOptionA(r, 31, &c, &n)); c |= 0x100; CHECK(InternetSetOptionA(r, 31, &c, 4) && HttpSendRequestA(r, 0, 0, 0, 0)); InternetCloseHandle(r); InternetCloseHandle(k2); InternetCloseHandle(k); InternetCloseHandle(s);
    s = InternetOpenA("test/4", 1, 0, 0, 0x10000000); net_bell = CreateEventA(0, 0, 0, 0); InternetSetStatusCallbackA(s, net_later); char u[100]; sprintf(u, "https://localhost:%d/hello", port("GOOD")); CHECK(!InternetOpenUrlA(s, u, 0, 0, 0, 5) && GetLastError() == ERROR_IO_PENDING); CHECK(!WaitForSingleObject(net_bell, 9000) && net_result && InternetReadFile((HINTERNET)net_result, got, 50, &n) && n == 16); InternetCloseHandle((HINTERNET)net_result); InternetCloseHandle(s);
    n = 100; CHECK(InternetCombineUrlA("http://a/b/c", "../d e", b, &n, 0)); SAME(b, "http://a/d%20e");
    sprintf(u, "https://localhost:%d/big", port("GOOD")); CHECK(URLDownloadToFileA(0, u, "had.txt", 0, 0) == S_OK); WIN32_FILE_ATTRIBUTE_DATA d; CHECK(GetFileAttributesExA("had.txt", 0, &d) && d.nFileSizeLow == 2400000); sprintf(u, "https://localhost:%d/hello", port("UNKNOWN")); CHECK(URLDownloadToFileA(0, u, "had.txt", 0, 0) == INET_E_INVALID_CERTIFICATE); CHECK(GetFileAttributesExA("had.txt", 0, &d) && d.nFileSizeLow == 2400000); sprintf(u, "http://localhost:%d/no", port("PLAIN")); CHECK(URLDownloadToFileA(0, u, "none.txt", 0, 0) == INET_E_OBJECT_NOT_FOUND && GetFileAttributesA("none.txt") == INVALID_FILE_ATTRIBUTES); DeleteFileA("had.txt");
}

// ---- schannel: the program does the sending
static PSecurityFunctionTableW F; static CredHandle cred; static CtxtHandle ctx; static char in[70000]; static DWORD in_n; static SecPkgContext_StreamSizes Z;
static SOCKET dial(const char *to) { SOCKET s = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in a = {AF_INET, htons(port(to))}; a.sin_addr.s_addr = htonl(INADDR_LOOPBACK); return connect(s, (void *)&a, sizeof a) ? INVALID_SOCKET : s; }
static SECURITY_STATUS shake(SOCKET s, WCHAR *host, int spoken) {
    DWORD req = ISC_REQ_CONFIDENTIALITY | ISC_REQ_STREAM | ISC_REQ_ALLOCATE_MEMORY | ISC_REQ_SEQUENCE_DETECT | ISC_REQ_REPLAY_DETECT, got_f; SECURITY_STATUS r; int first = 1; in_n = 0;
    struct { DWORD all; DWORD ext; WORD n; char b[9]; } al = {15, 2, 9, "\x08http/1.1"};
    for (;;) {
        SecBuffer o[2] = {{0, SECBUFFER_TOKEN, 0}, {0, SECBUFFER_ALERT, 0}}, i[2] = {{in_n, SECBUFFER_TOKEN, in}, {0, SECBUFFER_EMPTY, 0}}; SecBufferDesc od = {SECBUFFER_VERSION, 2, o}, id = {SECBUFFER_VERSION, 2, i};
        if (first && spoken) { i[0].cbBuffer = 19; i[0].BufferType = SECBUFFER_APPLICATION_PROTOCOLS; i[0].pvBuffer = &al; id.cBuffers = 1; }
        r = F->InitializeSecurityContextW(&cred, first ? 0 : &ctx, host, req, 0, 0, first && !spoken ? 0 : &id, 0, first ? &ctx : 0, &od, &got_f, 0);
        if (o[0].cbBuffer && o[0].pvBuffer) { send(s, o[0].pvBuffer, o[0].cbBuffer, 0); F->FreeContextBuffer(o[0].pvBuffer); }
        if (r != SEC_E_INCOMPLETE_MESSAGE && !first) { if (i[1].BufferType == SECBUFFER_EXTRA) { memmove(in, in + in_n - i[1].cbBuffer, i[1].cbBuffer); in_n = i[1].cbBuffer; } else in_n = 0; }
        first = 0;
        if (r != SEC_I_CONTINUE_NEEDED && r != SEC_E_INCOMPLETE_MESSAGE) return r;
        if (r == SEC_I_CONTINUE_NEEDED && in_n) continue;
        // (a few at a time, so that pieces arrive torn apart)
        int n = recv(s, in + in_n, 700, 0); if (n <= 0) return -1; in_n += n;
    }
}
static int say(SOCKET s, const char *t) { static char b[20000]; DWORD n = strlen(t); memcpy(b + Z.cbHeader, t, n); SecBuffer v[4] = {{Z.cbHeader, SECBUFFER_STREAM_HEADER, b}, {n, SECBUFFER_DATA, b + Z.cbHeader}, {Z.cbTrailer, SECBUFFER_STREAM_TRAILER, b + Z.cbHeader + n}, {0, SECBUFFER_EMPTY, 0}}; SecBufferDesc d = {SECBUFFER_VERSION, 4, v}; if (F->EncryptMessage(&ctx, 0, &d, 0)) return 0; int all = v[0].cbBuffer + v[1].cbBuffer + v[2].cbBuffer; return send(s, b, all, 0) == all; }
static SECURITY_STATUS hear(SOCKET s) {
    had = 0; for (;;) {
        if (in_n) { SecBuffer v[4] = {{in_n, SECBUFFER_DATA, in}}; SecBufferDesc d = {SECBUFFER_VERSION, 4, v}; SECURITY_STATUS r = F->DecryptMessage(&ctx, &d, 0, 0);
            if (r == SEC_I_CONTEXT_EXPIRED) return r; if (r && r != SEC_E_INCOMPLETE_MESSAGE) return r;
            if (!r) { DWORD left = 0; for (int i = 0; i < 4; i++) { if (v[i].BufferType == SECBUFFER_DATA) { memcpy(got + had, v[i].pvBuffer, v[i].cbBuffer); had += v[i].cbBuffer; } } for (int i = 0; i < 4; i++) if (v[i].BufferType == SECBUFFER_EXTRA) { left = v[i].cbBuffer; memmove(in, v[i].pvBuffer, left); } in_n = left; got[had] = 0; if (left) continue; } }
        int n = recv(s, in + in_n, sizeof in - in_n, 0); if (n <= 0) return 1; in_n += n;
    }
}
static SECURITY_STATUS credentials(DWORD flags, DWORD which) { SCHANNEL_CRED c = {SCHANNEL_CRED_VERSION}; c.dwFlags = flags; c.grbitEnabledProtocols = which; TimeStamp t; return F->AcquireCredentialsHandleW(0, UNISP_NAME_W, SECPKG_CRED_OUTBOUND, 0, &c, 0, 0, &cred, &t); }
static DWORD judged(const WCHAR *host, DWORD revoke, PCCERT_CONTEXT *out) {
    PCCERT_CONTEXT c = 0; if (F->QueryContextAttributesW(&ctx, SECPKG_ATTR_REMOTE_CERT_CONTEXT, &c) || !c) return 1; LPSTR use = (LPSTR)szOID_PKIX_KP_SERVER_AUTH; CERT_CHAIN_PARA p = {sizeof p}; p.RequestedUsage.Usage.cUsageIdentifier = 1; p.RequestedUsage.Usage.rgpszUsageIdentifier = &use; PCCERT_CHAIN_CONTEXT ch; if (!CertGetCertificateChain(0, c, 0, c->hCertStore, &p, revoke, 0, &ch)) return 2;
    SSL_EXTRA_CERT_CHAIN_POLICY_PARA x = {{sizeof x}}; x.dwAuthType = AUTHTYPE_SERVER; x.pwszServerName = (WCHAR *)host; CERT_CHAIN_POLICY_PARA pp = {sizeof pp, 0, &x}; CERT_CHAIN_POLICY_STATUS st = {sizeof st}; if (!CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, ch, &pp, &st)) return 3;
    if (out) { CHECK(ch->cChain == 1 && ch->rgpChain[0]->cElement == 3 && ch->TrustStatus.dwErrorStatus == 0); *out = CertDuplicateCertificateContext(c); } CertFreeCertificateChain(ch); CertFreeCertificateContext(c); return st.dwError;
}
static void by_schannel(void) {
    F = InitSecurityInterfaceW(); CHECK(F && F->dwVersion >= 1); DWORD both[2] = {SP_PROT_TLS1_2_CLIENT, 0};
    for (int i = 0; i < 2; i++) {
        CHECK(credentials(SCH_CRED_AUTO_CRED_VALIDATION | SCH_CRED_NO_DEFAULT_CREDS, both[i]) == SEC_E_OK); SOCKET s = dial("GOOD"); CHECK(shake(s, L"localhost", 1) == SEC_E_OK);
        SecPkgContext_ConnectionInfo ci; CHECK(!F->QueryContextAttributesW(&ctx, SECPKG_ATTR_CONNECTION_INFO, &ci) && ci.dwProtocol == (i ? 0x2000u : SP_PROT_TLS1_2_CLIENT) && ci.dwCipherStrength >= 128); CHECK(!F->QueryContextAttributesW(&ctx, SECPKG_ATTR_STREAM_SIZES, &Z) && Z.cbMaximumMessage == 16384);
        CHECK(say(s, "GET /hello HTTP/1.1\r\nHost: localhost\r\n\r\n") && say(s, "GET /big HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")); SECURITY_STATUS r = hear(s); CHECK(r == SEC_I_CONTEXT_EXPIRED || r == 1); CHECK(had > 2400000 && strstr(got, "hello from here") && strstr(got, "0299999\n"));
        DWORD bye = SCHANNEL_SHUTDOWN, f; SecBuffer b = {4, SECBUFFER_TOKEN, &bye}, o = {0, SECBUFFER_TOKEN, 0}; SecBufferDesc d = {SECBUFFER_VERSION, 1, &b}, od = {SECBUFFER_VERSION, 1, &o}; CHECK(!F->ApplyControlToken(&ctx, &d) && !F->InitializeSecurityContextW(&cred, &ctx, L"localhost", ISC_REQ_ALLOCATE_MEMORY, 0, 0, 0, 0, 0, &od, &f, 0) && o.cbBuffer > 5); F->FreeContextBuffer(o.pvBuffer); closesocket(s); CHECK(!F->DeleteSecurityContext(&ctx) && F->DeleteSecurityContext(&ctx));
        struct { const char *who; SECURITY_STATUS r; } bad[] = {{"OLD", SEC_E_CERT_EXPIRED}, {"ELSEWHERE", SEC_E_WRONG_PRINCIPAL}, {"UNKNOWN", SEC_E_UNTRUSTED_ROOT}}; for (int j = 0; j < 3; j++) { s = dial(bad[j].who); r = shake(s, L"localhost", 0); if (r != bad[j].r) { wrong++; printf("%s by schannel: %lx and not %lx\n", bad[j].who, r, bad[j].r); } F->DeleteSecurityContext(&ctx); closesocket(s); }
        F->FreeCredentialsHandle(&cred);
    }
    // the program looks for itself
    CHECK(credentials(SCH_CRED_MANUAL_CRED_VALIDATION, 0) == SEC_E_OK); PCCERT_CONTEXT c = 0; SOCKET s = dial("GOOD"); CHECK(!shake(s, L"localhost", 0)); CHECK(judged(L"localhost", 0, &c) == 0 && judged(L"127.0.0.1", 0, 0) == 0 && judged(L"example.org", 0, 0) == (DWORD)CERT_E_CN_NO_MATCH); closesocket(s); F->DeleteSecurityContext(&ctx);
    struct { const char *who; DWORD r, revoke; } all[] = {{"OLD", CERT_E_EXPIRED}, {"ELSEWHERE", CERT_E_CN_NO_MATCH}, {"UNKNOWN", CERT_E_CHAINING}, {"STRANGER", CERT_E_UNTRUSTEDROOT}, {"VISITOR", CERT_E_WRONG_USAGE}, {"REVOKED", 0}, {"REVOKED", CRYPT_E_REVOKED, CERT_CHAIN_REVOCATION_CHECK_END_CERT}, {"LISTED", 0, CERT_CHAIN_REVOCATION_CHECK_CHAIN}};
    for (int j = 0; j < 8; j++) { s = dial(all[j].who); SECURITY_STATUS r = shake(s, L"localhost", 0); DWORD e = r ? r : judged(L"localhost", all[j].revoke, 0); if (e != all[j].r) { wrong++; printf("%s as the program sees it: %lx and not %lx\n", all[j].who, e, all[j].r); } F->DeleteSecurityContext(&ctx); closesocket(s); } F->FreeCredentialsHandle(&cred);
    CHECK(F->AcquireCredentialsHandleW(0, L"NTLM", SECPKG_CRED_OUTBOUND, 0, 0, 0, 0, &cred, 0) == SEC_E_SECPKG_NOT_FOUND);
    // and certificates by themselves
    if (!c) return; char b[300]; CHECK(CertGetNameStringA(c, CERT_NAME_DNS_TYPE, 0, 0, b, 300) == 10); SAME(b, "localhost"); CHECK(CertGetNameStringA(c, CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_NAME_ISSUER_FLAG, 0, b, 300)); SAME(b, "between"); CHECK(CertVerifyTimeValidity(0, c->pCertInfo) == 0 && c->pCertInfo->dwVersion == CERT_V3 && !strcmp(c->pCertInfo->SubjectPublicKeyInfo.Algorithm.pszObjId, szOID_ECC_PUBLIC_KEY)); CHECK(c->pCertInfo->SerialNumber.cbData == 2 && c->pCertInfo->SerialNumber.pbData[1] == 0x10); CHECK(CertFindExtension(szOID_SUBJECT_ALT_NAME2, c->pCertInfo->cExtension, c->pCertInfo->rgExtension));
    BYTE h[32]; DWORD n = 32; CHECK(CertGetCertificateContextProperty(c, CERT_SHA1_HASH_PROP_ID, h, &n) && n == 20); CRYPT_HASH_BLOB hb = {20, h}; HCERTSTORE m = CertOpenStore(CERT_STORE_PROV_MEMORY, 0, 0, 0, 0); CHECK(CertAddCertificateContextToStore(m, c, CERT_STORE_ADD_NEW, 0) && !CertAddCertificateContextToStore(m, c, CERT_STORE_ADD_NEW, 0) && GetLastError() == (DWORD)CRYPT_E_EXISTS); PCCERT_CONTEXT f = CertFindCertificateInStore(m, X509_ASN_ENCODING, 0, CERT_FIND_SHA1_HASH, &hb, 0); CHECK(f && f->cbCertEncoded == c->cbCertEncoded && !memcmp(f->pbCertEncoded, c->pbCertEncoded, c->cbCertEncoded)); CertFreeCertificateContext(f); CHECK(CertCloseStore(m, 0));
    HCERTSTORE root = CertOpenSystemStoreW(0, L"ROOT"); int k = 0; f = 0; while ((f = CertEnumCertificatesInStore(root, f))) { k++; CertGetNameStringA(f, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, 0, b, 300); } CHECK(k == 1); SAME(b, "The one for tests ca"); CHECK(!CertAddCertificateContextToStore(root, c, CERT_STORE_ADD_NEW, 0) && GetLastError() == ERROR_ACCESS_DENIED); CertCloseStore(root, 0);
    n = 0; CHECK(CertGetEnhancedKeyUsage(c, 0, 0, &n) && n); CERT_ENHKEY_USAGE *u = malloc(n); CHECK(CertGetEnhancedKeyUsage(c, 0, u, &n) && u->cUsageIdentifier == 1 && !strcmp(u->rgpszUsageIdentifier[0], szOID_PKIX_KP_SERVER_AUTH)); n = 300; CHECK(CryptBinaryToStringA((BYTE *)"any text", 8, CRYPT_STRING_BASE64 | CRYPT_STRING_NOCRLF, b, &n) && n == 12); SAME(b, "YW55IHRleHQ="); n = 32; CHECK(CryptStringToBinaryA(b, 0, CRYPT_STRING_ANY, h, &n, 0, 0) && n == 8 && !memcmp(h, "any text", 8)); CertFreeCertificateContext(c);
}

// ---- what's kept for the person
static int opens(const char *name) { FILE *f = fopen(name, "rb"); if (!f) return 1; static BYTE b[2000]; DATA_BLOB in = {fread(b, 1, 2000, f), b}, out, own = {4, (BYTE *)"salt"}; fclose(f); WCHAR *t; if (!CryptUnprotectData(&in, &t, &own, 0, 0, CRYPTPROTECT_UI_FORBIDDEN, &out)) return 2; int r = out.cbData == 10 && !memcmp(out.pbData, "a password", 10) && !wcscmp(t, L"mine") ? 73 : 3; LocalFree(out.pbData); LocalFree(t); return r; }
static void by_keeping(void) {
    DATA_BLOB a = {10, (BYTE *)"a password"}, own = {4, (BYTE *)"salt"}, k, x; CHECK(CryptProtectData(&a, L"mine", &own, 0, 0, CRYPTPROTECT_UI_FORBIDDEN, &k) && k.cbData > 60); int there = 0; for (DWORD i = 0; i + 8 < k.cbData; i++) there |= !memcmp(k.pbData + i, "password", 8); CHECK(!there);
    FILE *f = fopen("kept.bin", "wb"); fwrite(k.pbData, 1, k.cbData, f); fclose(f); CHECK(opens("kept.bin") == 73); CHECK(!CryptUnprotectData(&k, 0, 0, 0, 0, 0, &x) && GetLastError() == ERROR_INVALID_DATA); k.pbData[k.cbData - 1] ^= 1; CHECK(!CryptUnprotectData(&k, 0, &own, 0, 0, 0, &x) && GetLastError() == ERROR_INVALID_DATA); LocalFree(k.pbData);
    // (and the same program the next time it runs)
    STARTUPINFOA si = {sizeof si}; PROCESS_INFORMATION pi; char line[] = "secure.exe open kept.bin"; DWORD c = 0; CHECK(CreateProcessA(0, line, 0, 0, FALSE, 0, 0, 0, &si, &pi)); WaitForSingleObject(pi.hProcess, 20000); CHECK(GetExitCodeProcess(pi.hProcess, &c) && c == 73); CloseHandle(pi.hProcess); CloseHandle(pi.hThread); DeleteFileA("kept.bin");
}

int main(int argc, char **argv) {
    if (argc > 2 && !strcmp(argv[1], "open")) return opens(argv[2]);
    WSADATA w; WSAStartup(0x202, &w); setvbuf(stdout, 0, _IONBF, 0);
    printf("winhttp\n"); by_winhttp(); printf("wininet\n"); by_wininet(); printf("schannel\n"); by_schannel(); printf("keeping\n"); by_keeping();
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong); return wrong ? 1 : 74;
}
