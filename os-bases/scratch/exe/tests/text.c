// The rest that programs of text ask for: the registry, files by number, pipes, the network, other programs, timers, who you are. Checks each answer itself.
#define _WIN32_WINNT 0x0A00
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <tlhelp32.h>
#include <sddl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <io.h>
#include <fcntl.h>
#include <process.h>
#include <sys/stat.h>

static int wrong = 0;
#define CHECK(x) do { SetLastError(0); if (!(x)) { wrong++; printf("WRONG line %d: %s (error %lu)\n", __LINE__, #x, GetLastError()); } } while (0)
#define SAME(a, b) CHECK(!strcmp(a, b))
static volatile LONG worked = 0;
static void CALLBACK job(PTP_CALLBACK_INSTANCE i, void *w, PTP_WORK p) { InterlockedIncrement((volatile LONG *)w); }
static void CALLBACK tick(PTP_CALLBACK_INSTANCE i, void *w, PTP_TIMER t) { SetEvent((HANDLE)w); }
static void CALLBACK called(ULONG_PTR v) { worked = (LONG)v; }
static DWORD WINAPI later(void *h) { Sleep(60); DWORD n; WriteFile((HANDLE)h, "slow", 4, &n, 0); return 0; }

static void registry(void) {
    HKEY k, s; DWORD n, kind, was; char b[300]; WCHAR w[300]; FILETIME ft;
    CHECK(!RegCreateKeyExA(HKEY_CURRENT_USER, "Software\\Brackhorn Test\\Deep", 0, 0, 0, KEY_ALL_ACCESS, 0, &k, &was) && was == REG_CREATED_NEW_KEY);
    CHECK(!RegSetValueExA(k, "Name", 0, REG_SZ, (BYTE *)"h\xc3\xa9", 4)); DWORD v = 77; CHECK(!RegSetValueExW(k, L"Number", 0, REG_DWORD, (BYTE *)&v, 4)); CHECK(!RegSetValueExA(k, "", 0, REG_BINARY, (BYTE *)"\0\1\2", 3));
    CHECK(!RegSetValueExA(k, "Path", 0, REG_EXPAND_SZ, (BYTE *)"%SystemRoot%\\x", 15));
    n = 300; CHECK(!RegQueryValueExW(k, L"NAME", 0, &kind, (BYTE *)w, &n) && kind == REG_SZ && n == 6 && w[1] == 0xe9 && !w[2]);
    n = 300; CHECK(!RegQueryValueExA(k, "name", 0, &kind, (BYTE *)b, &n) && n == 4); SAME(b, "h\xc3\xa9");
    n = 2; CHECK(RegQueryValueExA(k, "name", 0, 0, (BYTE *)b, &n) == ERROR_MORE_DATA && n == 4); CHECK(RegQueryValueExA(k, "none", 0, 0, 0, &n) == ERROR_FILE_NOT_FOUND);
    n = 300; CHECK(!RegGetValueA(HKEY_CURRENT_USER, "Software\\Brackhorn Test\\Deep", "Path", RRF_RT_REG_SZ, &kind, b, &n) && kind == REG_SZ); SAME(b, "C:\\Windows\\x");
    n = 4; v = 0; CHECK(!RegGetValueW(k, 0, L"Number", RRF_RT_REG_DWORD, 0, &v, &n) && v == 77); CHECK(RegGetValueW(k, 0, L"Number", RRF_RT_REG_SZ, 0, 0, 0) == ERROR_UNSUPPORTED_TYPE);
    DWORD keys, longest, values, name, big; CHECK(!RegQueryInfoKeyW(k, 0, 0, 0, &keys, &longest, 0, &values, &name, &big, 0, &ft) && keys == 0 && values == 4 && name == 6);
    for (n = 0; ; n++) { DWORD len = 300; if (RegEnumValueA(k, n, b, &len, 0, 0, 0, 0)) break; } CHECK(n == 4);
    CHECK(!RegOpenKeyExA(HKEY_CURRENT_USER, "SOFTWARE\\brackhorn test", 0, KEY_READ, &s)); n = 300; CHECK(!RegEnumKeyExA(s, 0, b, &n, 0, 0, 0, 0) && n == 4); SAME(b, "Deep"); n = 300; CHECK(RegEnumKeyExA(s, 1, b, &n, 0, 0, 0, 0) == ERROR_NO_MORE_ITEMS);
    CHECK(RegDeleteKeyA(HKEY_CURRENT_USER, "Software\\Brackhorn Test") == ERROR_ACCESS_DENIED); CHECK(!RegDeleteValueA(k, "Number") && RegDeleteValueA(k, "Number") == ERROR_FILE_NOT_FOUND);
    CHECK(!RegCloseKey(k) && !RegCloseKey(s) && RegCloseKey(s)); CHECK(!RegDeleteTreeA(HKEY_CURRENT_USER, "Software\\Brackhorn Test")); CHECK(RegOpenKeyExA(HKEY_CURRENT_USER, "Software\\Brackhorn Test", 0, KEY_READ, &k) == ERROR_FILE_NOT_FOUND);
    // what programs look for when they start, and the kinds of files: both at once
    n = 300; CHECK(!RegGetValueA(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuild", RRF_RT_REG_SZ, 0, b, &n)); SAME(b, "22631");
    CHECK(!RegCreateKeyA(HKEY_CURRENT_USER, "Software\\Classes\\.brack", &k) && !RegSetValueExA(k, 0, 0, REG_SZ, (BYTE *)"mine", 5)); RegCloseKey(k); n = 300; CHECK(!RegGetValueA(HKEY_CLASSES_ROOT, ".brack", 0, RRF_RT_REG_SZ, 0, b, &n)); SAME(b, "mine");
}

static void numbers(void) {
    char b[100] = {0}; int p[2], n; struct _stat64 st;
    int f = _open("numbers.txt", _O_CREAT | _O_TRUNC | _O_RDWR | _O_TEXT, _S_IREAD | _S_IWRITE); CHECK(f > 2 && f < 10); CHECK(_write(f, "one\ntwo\n", 8) == 8); CHECK(_lseek(f, 0, SEEK_END) == 10); CHECK(_lseek(f, 0, SEEK_SET) == 0 && _read(f, b, 99) == 8); b[8] = 0; SAME(b, "one\ntwo\n");
    CHECK(!_fstat64(f, &st) && st.st_size == 10 && (st.st_mode & _S_IFREG)); int g = _dup(f); CHECK(g != f && _filelengthi64(g) == 10); CHECK(!_close(f) && _close(f) == -1 && !_close(g)); CHECK(_open("no such file", _O_RDONLY) == -1 && errno == ENOENT);
    CHECK(!_pipe(p, 512, _O_BINARY) && _write(p[1], "through", 7) == 7); _close(p[1]); memset(b, 0, 100); CHECK(_read(p[0], b, 99) == 7 && _read(p[0], b + 7, 9) == 0); SAME(b, "through"); _close(p[0]);
    // the program's own output somewhere else for a while, and another program's with it
    fflush(stdout); int out = _dup(1); f = _open("out.txt", _O_CREAT | _O_TRUNC | _O_WRONLY, 0600); CHECK(!_dup2(f, 1)); _close(f); printf("here\n"); fflush(stdout);
    char small[] = "small.exe"; n = (int)_spawnl(_P_WAIT, small, small, "there", (char *)0); _dup2(out, 1); _close(out); CHECK(n == 9);
    FILE *t = fopen("out.txt", "r"); CHECK(t && fgets(b, 99, t)); SAME(b, "here\n"); CHECK(fgets(b, 99, t)); SAME(b, "small: there\n"); CHECK(!fgets(b, 99, t) && feof(t)); fclose(t);
    t = fopen("out.txt", "r+"); CHECK(t && fileno(t) > 2); ungetc('x', t); CHECK(fgetc(t) == 'x' && fgetc(t) == 'h'); fclose(t); CHECK(!_unlink("out.txt") && !_unlink("numbers.txt"));
}

static void surroundings(void) {
    char b[10]; CHECK(_putenv("BRACK=one") == 0 && !strcmp(getenv("brack"), "one")); int n = 0, found = 0; for (char **e = _environ; *e; e++) { n++; found += !strcmp(*e, "BRACK=one"); } CHECK(found == 1); CHECK(!_putenv("BRACK=") && !getenv("BRACK")); int m = 0; for (char **e = _environ; *e; e++) m++; CHECK(m == n - 1);
    CHECK(GetEnvironmentVariableA("Path", b, 0) > 9); CHECK(_snprintf(0, 0, "%d", 12345) == 5 && _snprintf(b, 3, "%d", 12345) == -1);
}

static DWORD WINAPI shout(void *h) { static char big[300000]; for (int i = 0; i < 300000; i++) big[i] = i * 7; DWORD n; return WriteFile(h, big, 300000, &n, 0) && n == 300000; }

static void pipes(void) {
    char b[100] = {0}; DWORD n; OVERLAPPED o = {0}; o.hEvent = CreateEventA(0, TRUE, FALSE, 0);
    HANDLE s = CreateNamedPipeA("\\\\.\\pipe\\brackhorn test", PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED, PIPE_TYPE_BYTE, 1, 512, 512, 0, 0); CHECK(s != INVALID_HANDLE_VALUE);
    CHECK(!ConnectNamedPipe(s, &o) && GetLastError() == ERROR_IO_PENDING);
    HANDLE c = CreateFileA("\\\\.\\pipe\\Brackhorn Test", GENERIC_READ | GENERIC_WRITE, 0, 0, OPEN_EXISTING, 0, 0); CHECK(c != INVALID_HANDLE_VALUE); CHECK(WaitForSingleObject(o.hEvent, 3000) == WAIT_OBJECT_0);
    CHECK(!ReadFile(s, b, 99, 0, &o) && GetLastError() == ERROR_IO_PENDING); CHECK(!GetOverlappedResult(s, &o, &n, FALSE) && GetLastError() == ERROR_IO_INCOMPLETE);
    CHECK(WriteFile(c, "hello", 5, &n, 0) && n == 5); CHECK(GetOverlappedResult(s, &o, &n, TRUE) && n == 5); SAME(b, "hello");
    CHECK(WriteFile(c, "peek", 4, &n, 0)); DWORD there; memset(b, 0, 100); CHECK(PeekNamedPipe(s, b, 2, &n, &there, 0) && n == 2 && there == 4); SAME(b, "pe");
    // asked for and then not wanted any more
    HANDLE r, w; CHECK(ReadFile(s, b, 4, 0, &o) || GetOverlappedResult(s, &o, &n, TRUE)); CHECK(!ReadFile(s, b, 9, 0, &o) && CancelIoEx(s, &o)); CHECK(!GetOverlappedResult(s, &o, &n, TRUE) && GetLastError() == ERROR_OPERATION_ABORTED);
    CloseHandle(c); CHECK(!ReadFile(s, b, 9, &n, &o) && (GetLastError() == ERROR_BROKEN_PIPE || (!GetOverlappedResult(s, &o, &n, TRUE) && GetLastError() == ERROR_BROKEN_PIPE))); CloseHandle(s);
    // each message by itself: too long for the room, looked at, with nothing in it, and asked and answered at once
    const char *name = "\\\\.\\pipe\\brackhorn words"; s = CreateNamedPipeA(name, PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED, PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE, 2, 512, 512, 0, 0); CHECK(s != INVALID_HANDLE_VALUE); CHECK(CreateNamedPipeA(name, PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE, 2, 0, 0, 0, 0) == INVALID_HANDLE_VALUE);
    c = CreateFileA(name, GENERIC_READ | GENERIC_WRITE, 0, 0, OPEN_EXISTING, 0, 0); CHECK(c != INVALID_HANDLE_VALUE); CHECK(WriteFile(c, "first one", 9, &n, 0) && n == 9 && WriteFile(c, "", 0, &n, 0) && WriteFile(c, "third", 5, &n, 0)); CHECK(!ConnectNamedPipe(s, 0) && GetLastError() == ERROR_PIPE_CONNECTED);
    DWORD left; memset(b, 0, 100); CHECK(PeekNamedPipe(s, b, 5, &n, &there, &left) && n == 5 && there == 14 && left == 4); SAME(b, "first"); memset(b, 0, 100); CHECK(!ReadFile(s, b, 5, &n, 0) && GetLastError() == ERROR_MORE_DATA && n == 5); CHECK(ReadFile(s, b + 5, 90, &n, 0) && n == 4); SAME(b, "first one"); CHECK(ReadFile(s, b, 99, &n, 0) && n == 0); memset(b, 0, 100); CHECK(ReadFile(s, b, 99, &n, 0) && n == 5); SAME(b, "third");
    ResetEvent(o.hEvent); CHECK(!ReadFile(s, b, 3, 0, &o) && GetLastError() == ERROR_IO_PENDING); CHECK(WriteFile(c, "later", 5, &n, 0)); CHECK(!GetOverlappedResult(s, &o, &n, TRUE) && GetLastError() == ERROR_MORE_DATA && n == 3); CHECK(ReadFile(s, b + 3, 9, 0, &o) || GetOverlappedResult(s, &o, &n, TRUE)); CHECK(!memcmp(b, "later", 5));
    DWORD how = PIPE_READMODE_MESSAGE, kind; CHECK(!TransactNamedPipe(c, "x", 1, b, 9, &n, 0) && GetLastError() == ERROR_BAD_PIPE); CHECK(SetNamedPipeHandleState(c, &how, 0, 0) && GetNamedPipeInfo(s, &kind, 0, 0, 0) && kind == (PIPE_SERVER_END | PIPE_TYPE_MESSAGE)); CHECK(WriteFile(s, "answer", 6, &n, 0)); memset(b, 0, 100); CHECK(TransactNamedPipe(c, "ask", 3, b, 99, &n, 0) && n == 6); SAME(b, "answer"); memset(b, 0, 100); CHECK((ReadFile(s, b, 99, &n, &o) || GetOverlappedResult(s, &o, &n, TRUE)) && n == 3); SAME(b, "ask");
    static char big[300000], back[300000]; for (int i = 0; i < 300000; i++) big[i] = i * 7; HANDLE wt = CreateThread(0, 0, shout, (void *)c, 0, 0); DWORD all = 0; BOOL done = FALSE; while (!done && all < 300000) { DWORD k = 0; OVERLAPPED q = {0}; q.hEvent = o.hEvent; done = ReadFile(s, back + all, 70000, 0, &q) || GetLastError() == ERROR_IO_PENDING; done = GetOverlappedResult(s, &q, &k, TRUE); if (!done && GetLastError() != ERROR_MORE_DATA) break; all += k; } CHECK(done && all == 300000 && !memcmp(big, back, 300000)); WaitForSingleObject(wt, INFINITE); CloseHandle(wt);
    CloseHandle(c); CHECK(!ReadFile(s, b, 9, &n, 0) && GetLastError() == ERROR_BROKEN_PIPE); CloseHandle(s);
    // what's done is said at a port
    HANDLE p = CreateIoCompletionPort(INVALID_HANDLE_VALUE, 0, 0, 0); ULONG_PTR key; OVERLAPPED *which; CHECK(PostQueuedCompletionStatus(p, 5, 6, &o)); CHECK(GetQueuedCompletionStatus(p, &n, &key, &which, 0) && n == 5 && key == 6 && which == &o); CHECK(!GetQueuedCompletionStatus(p, &n, &key, &which, 20) && GetLastError() == WAIT_TIMEOUT && !which); CloseHandle(p);
    // one that's read while another thread is still about to write
    CHECK(CreatePipe(&r, &w, 0, 0)); HANDLE t = CreateThread(0, 0, later, w, 0, 0); memset(b, 0, 100); CHECK(ReadFile(r, b, 99, &n, 0) && n == 4); SAME(b, "slow"); WaitForSingleObject(t, INFINITE); CloseHandle(t); CloseHandle(w); CHECK(!ReadFile(r, b, 9, &n, 0) && GetLastError() == ERROR_BROKEN_PIPE); CloseHandle(r);
}

static void network(void) {
    WSADATA d; char b[100] = {0}; CHECK(!WSAStartup(MAKEWORD(2, 2), &d) && d.wVersion == 0x202 && strlen(d.szSystemStatus)); struct sockaddr_in a = {0}, from; int n = sizeof a; u_long yes = 1;
    SOCKET s = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP); CHECK(s != INVALID_SOCKET); a.sin_family = AF_INET; a.sin_addr.s_addr = htonl(INADDR_LOOPBACK); CHECK(!bind(s, (void *)&a, sizeof a) && !listen(s, SOMAXCONN)); CHECK(!getsockname(s, (void *)&a, &n) && a.sin_port);
    SAME(inet_ntoa(a.sin_addr), "127.0.0.1"); CHECK(inet_addr("10.1.2.3") == htonl(0x0a010203) && inet_addr("10.257.0.0") == INADDR_NONE);
    WSAEVENT e = WSACreateEvent(); CHECK(!WSAEventSelect(s, e, FD_ACCEPT)); CHECK(accept(s, 0, 0) == INVALID_SOCKET && WSAGetLastError() == WSAEWOULDBLOCK);
    SOCKET c = socket(AF_INET, SOCK_STREAM, 0); CHECK(!connect(c, (void *)&a, sizeof a)); CHECK(WSAWaitForMultipleEvents(1, &e, FALSE, 3000, FALSE) == WSA_WAIT_EVENT_0); WSANETWORKEVENTS ev; CHECK(!WSAEnumNetworkEvents(s, e, &ev) && ev.lNetworkEvents == FD_ACCEPT && !ev.iErrorCode[FD_ACCEPT_BIT]);
    n = sizeof from; SOCKET t = accept(s, (void *)&from, &n); CHECK(t != INVALID_SOCKET && from.sin_family == AF_INET);
    fd_set r; FD_ZERO(&r); FD_SET(t, &r); struct timeval tv = {0, 20000}; CHECK(select(0, &r, 0, 0, &tv) == 0 && !FD_ISSET(t, &r)); CHECK(send(c, "over there", 10, 0) == 10); FD_SET(t, &r); FD_SET(s, &r); tv.tv_sec = 3; CHECK(select(0, &r, 0, 0, &tv) == 1 && FD_ISSET(t, &r) && !FD_ISSET(s, &r));
    CHECK(recv(t, b, 4, 0) == 4 && !memcmp(b, "over", 4)); CHECK(!ioctlsocket(t, FIONREAD, &yes) && yes == 6); WSABUF two[2] = {{3, b}, {50, b + 3}}; DWORD got, fl = 0; CHECK(!WSARecv(t, two, 2, &got, &fl, 0, 0) && got == 6 && !memcmp(b, " there", 6));
    yes = 1; CHECK(!ioctlsocket(t, FIONBIO, &yes) && recv(t, b, 9, 0) == -1 && WSAGetLastError() == WSAEWOULDBLOCK); int v = 1, l = sizeof v; CHECK(!setsockopt(c, IPPROTO_TCP, TCP_NODELAY, (char *)&v, l)); v = 0; CHECK(!getsockopt(c, IPPROTO_TCP, TCP_NODELAY, (char *)&v, &l) && v); v = 1500; CHECK(!setsockopt(c, SOL_SOCKET, SO_RCVTIMEO, (char *)&v, l)); v = 0; CHECK(!getsockopt(c, SOL_SOCKET, SO_RCVTIMEO, (char *)&v, &l) && v == 1500);
    OVERLAPPED o = {0}; o.hEvent = e; WSAResetEvent(e); WSABUF one = {9, b}; fl = 0; CHECK(WSARecv(t, &one, 1, 0, &fl, &o, 0) == -1 && WSAGetLastError() == WSA_IO_PENDING); CHECK(send(c, "abc", 3, 0) == 3); CHECK(WSAGetOverlappedResult(t, &o, &got, TRUE, &fl) && got == 3);
    CHECK(!shutdown(c, SD_SEND)); u_long no = 0; ioctlsocket(t, FIONBIO, &no); CHECK(recv(t, b, 9, 0) == 0); CHECK(!closesocket(c) && !closesocket(t) && !closesocket(s)); CHECK(closesocket(s) == -1 && WSAGetLastError() == WSAENOTSOCK);
    struct addrinfo h = {0}, *i; h.ai_family = AF_INET; h.ai_socktype = SOCK_STREAM; CHECK(!getaddrinfo("localhost", "80", &h, &i) && i->ai_family == AF_INET && ((struct sockaddr_in *)i->ai_addr)->sin_port == htons(80) && ((struct sockaddr_in *)i->ai_addr)->sin_addr.s_addr == htonl(INADDR_LOOPBACK)); CHECK(!getnameinfo(i->ai_addr, (int)i->ai_addrlen, b, 100, 0, 0, NI_NUMERICHOST)); SAME(b, "127.0.0.1"); freeaddrinfo(i);
    h.ai_family = AF_INET6; h.ai_flags = AI_NUMERICHOST; CHECK(!getaddrinfo("::1", 0, &h, &i) && i->ai_family == AF_INET6 && i->ai_family == 23 && i->ai_addr->sa_family == 23 && ((struct sockaddr_in6 *)i->ai_addr)->sin6_addr.s6_addr[15] == 1); freeaddrinfo(i); struct hostent *he = gethostbyname("localhost"); CHECK(he && he->h_length == 4 && *(u_long *)he->h_addr_list[0] == htonl(INADDR_LOOPBACK) && !he->h_aliases[0]); CHECK(!gethostname(b, 100) && *b); WSACleanup();
}

static void others(void) {
    PROCESSENTRY32 e; e.dwSize = sizeof e; HANDLE h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); int me = 0, from = 0; DWORD who = 0; for (BOOL ok = Process32First(h, &e); ok; ok = Process32Next(h, &e)) if (e.th32ProcessID == GetCurrentProcessId()) me = !_stricmp(e.szExeFile, "text.exe") && (who = e.th32ParentProcessID) && e.cntThreads > 0; for (BOOL ok = Process32First(h, &e); ok; ok = Process32Next(h, &e)) from += e.th32ProcessID == who; CHECK(me && from == 1); HANDLE up = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, who); FILETIME t1, t2, t3, t4, m1; CHECK(up && GetProcessTimes(up, &t1, &t2, &t3, &t4) && GetProcessTimes(GetCurrentProcess(), &m1, &t2, &t3, &t4) && CompareFileTime(&t1, &m1) <= 0); CloseHandle(up); CloseHandle(h);
    h = OpenProcess(PROCESS_QUERY_INFORMATION, FALSE, GetCurrentProcessId()); DWORD c; CHECK(h && GetExitCodeProcess(h, &c) && c == STILL_ACTIVE && WaitForSingleObject(h, 0) == WAIT_TIMEOUT); CloseHandle(h); CHECK(!OpenProcess(PROCESS_TERMINATE, FALSE, who) && !OpenProcess(PROCESS_TERMINATE, FALSE, 1) && GetLastError() == ERROR_ACCESS_DENIED);
    int v = 5, w = 0; SIZE_T n; CHECK(ReadProcessMemory(GetCurrentProcess(), &v, &w, 4, &n) && n == 4 && w == 5); CHECK(!ReadProcessMemory(GetCurrentProcess(), (void *)16, &w, 4, &n));
    // one that doesn't end by itself
    STARTUPINFOA si = {sizeof si}; PROCESS_INFORMATION pi; char line[] = "text.exe wait"; CHECK(CreateProcessA(0, line, 0, 0, FALSE, 0, 0, 0, &si, &pi)); CHECK(WaitForSingleObject(pi.hProcess, 50) == WAIT_TIMEOUT); CHECK(TerminateProcess(pi.hProcess, 3) && WaitForSingleObject(pi.hProcess, 5000) == WAIT_OBJECT_0);
    // an event and a file that the next program gets by their numbers
    SECURITY_ATTRIBUTES sa = {sizeof sa, 0, TRUE}; HANDLE r, wr; CHECK(CreatePipe(&r, &wr, &sa, 0)); SetHandleInformation(r, HANDLE_FLAG_INHERIT, 0); char cmd[60], b[20] = {0}; sprintf(cmd, "text.exe say %u", (unsigned)(ULONG_PTR)wr); CHECK(CreateProcessA(0, cmd, 0, 0, TRUE, 0, 0, 0, &si, &pi)); CloseHandle(wr); CHECK(ReadFile(r, b, 19, &c, 0) && c == 4); SAME(b, "said"); WaitForSingleObject(pi.hProcess, 5000); CHECK(!ReadFile(r, b, 19, &c, 0) && GetLastError() == ERROR_BROKEN_PIPE); CloseHandle(r);
    // who it is
    HANDLE t; BYTE u[200]; char *sid, name[100], dom[100]; DWORD nn = 100, dn = 100; SID_NAME_USE kind; CHECK(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &t)); CHECK(!GetTokenInformation(t, TokenUser, 0, 0, &c) && GetLastError() == ERROR_INSUFFICIENT_BUFFER && c > 20); CHECK(GetTokenInformation(t, TokenUser, u, 200, &c)); PSID me2 = ((TOKEN_USER *)u)->User.Sid; CHECK(IsValidSid(me2) && ConvertSidToStringSidA(me2, &sid) && !strncmp(sid, "S-1-5-21-", 9)); LocalFree(sid); CHECK(LookupAccountSidA(0, me2, name, &nn, dom, &dn, &kind) && kind == SidTypeUser && !strcmp(name, getenv("USERNAME")));
    SID_IDENTIFIER_AUTHORITY nt = {SECURITY_NT_AUTHORITY}; PSID admins; BOOL yes = TRUE; CHECK(AllocateAndInitializeSid(&nt, 2, 32, 544, 0, 0, 0, 0, 0, 0, &admins) && CheckTokenMembership(0, admins, &yes) && !yes); FreeSid(admins); BYTE g[600]; CHECK(GetTokenInformation(t, TokenGroups, g, 600, &c) && ((TOKEN_GROUPS *)g)->GroupCount >= 3 && IsValidSid(((TOKEN_GROUPS *)g)->Groups[2].Sid)); CloseHandle(t);
}

static void prompt(void) {
    CHECK(system(0) == 1 && system("exit 3010") == 3010); FILE *f = fopen("said.bat", "wb"); fputs("@echo %~n0-%~1-%MINE%\r\n@exit /b 300\r\n", f); fclose(f);
    SetEnvironmentVariableA("MINE", "/x"); CHECK(system("said.bat \"a b\" > said.txt") == 300); char b[60] = {0}; f = fopen("said.txt", "rb"); CHECK(f && fgets(b, 59, f)); if (f) fclose(f); SAME(b, "said-a b-/x\r\n");
    STARTUPINFOA si = {sizeof si}; PROCESS_INFORMATION pi; char line[] = "said.bat q"; DWORD c = 0; CHECK(CreateProcessA(0, line, 0, 0, FALSE, 0, 0, 0, &si, &pi)); WaitForSingleObject(pi.hProcess, 9000); CHECK(GetExitCodeProcess(pi.hProcess, &c) && c == 300); CloseHandle(pi.hProcess); CloseHandle(pi.hThread);
    // another program as a file: read from, and written to
    char o[100] = {0}; f = _popen("echo hi there& exit 7", "rt"); CHECK(f && fgets(o, 99, f)); SAME(o, "hi there\n"); CHECK(f && !fgets(o, 99, f) && _pclose(f) == 7); f = _popen("findstr /n b > heard.txt", "w"); CHECK(f && fputs("abc\nxyz\n", f) >= 0 && _pclose(f) == 0); f = fopen("heard.txt", "r"); memset(o, 0, 100); CHECK(f && fgets(o, 99, f)); SAME(o, "1:abc\n"); if (f) fclose(f); DeleteFileA("heard.txt");
    char where[MAX_PATH]; CHECK(GetEnvironmentVariableA("ComSpec", where, MAX_PATH) && GetFileAttributesA(where) != INVALID_FILE_ATTRIBUTES); DeleteFileA("said.bat"); DeleteFileA("said.txt");
}

static void times(void) {
    HANDLE t = CreateWaitableTimerA(0, FALSE, 0); LARGE_INTEGER at; at.QuadPart = -400000; DWORD a = GetTickCount(); CHECK(SetWaitableTimer(t, &at, 0, 0, 0, FALSE)); CHECK(WaitForSingleObject(t, 5) == WAIT_TIMEOUT && WaitForSingleObject(t, 3000) == WAIT_OBJECT_0 && GetTickCount() - a >= 38); CHECK(WaitForSingleObject(t, 5) == WAIT_TIMEOUT); CloseHandle(t);
    PTP_WORK w = CreateThreadpoolWork(job, (void *)&worked, 0); for (int i = 0; i < 50; i++) SubmitThreadpoolWork(w); WaitForThreadpoolWorkCallbacks(w, FALSE); CHECK(worked == 50); CloseThreadpoolWork(w);
    HANDLE e = CreateEventA(0, FALSE, FALSE, 0); PTP_TIMER p = CreateThreadpoolTimer(tick, e, 0); FILETIME ft; at.QuadPart = -100000; memcpy(&ft, &at, 8); SetThreadpoolTimer(p, &ft, 0, 0); CHECK(WaitForSingleObject(e, 3000) == WAIT_OBJECT_0); WaitForThreadpoolTimerCallbacks(p, TRUE); CloseThreadpoolTimer(p);
    CHECK(QueueUserAPC(called, GetCurrentThread(), 7)); CHECK(worked == 50 && SleepEx(0, TRUE) == WAIT_IO_COMPLETION && worked == 7);
    LONG v = 1, was = 1; CHECK(!WaitOnAddress(&v, &was, 4, 20) && GetLastError() == ERROR_TIMEOUT); v = 2; CHECK(WaitOnAddress(&v, &was, 4, INFINITE)); BYTE one = 1, o1 = 1; CHECK(!WaitOnAddress(&one, &o1, 1, 10));
    TIME_ZONE_INFORMATION z; CHECK(GetTimeZoneInformation(&z) != TIME_ZONE_ID_INVALID && z.StandardName[0]); SYSTEMTIME s = {2026, 7, 0, 4, 12, 0, 0, 0}, l, u; CHECK(SystemTimeToTzSpecificLocalTime(0, &s, &l) && TzSpecificLocalTimeToSystemTime(0, &l, &u) && u.wHour == 12 && u.wDay == 4); WORD d, h; CHECK(SystemTimeToFileTime(&s, &ft) && FileTimeToDosDateTime(&ft, &d, &h) && d == ((46 << 9) | (7 << 5) | 4) && h == 12 << 11);
}

static void folders(void) {
    char b[1000]; WCHAR w[100]; DWORD n; CHECK(CreateDirectoryA("looked at", 0)); HANDLE h = CreateFileA("looked at", FILE_LIST_DIRECTORY, 7, 0, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED, 0); OVERLAPPED o = {0}; o.hEvent = CreateEventA(0, TRUE, FALSE, 0);
    CHECK(h != INVALID_HANDLE_VALUE && ReadDirectoryChangesW(h, b, sizeof b, TRUE, FILE_NOTIFY_CHANGE_FILE_NAME, 0, &o, 0)); CHECK(WaitForSingleObject(o.hEvent, 20) == WAIT_TIMEOUT); CloseHandle(CreateFileA("looked at\\new.txt", GENERIC_WRITE, 0, 0, CREATE_NEW, 0, 0));
    CHECK(WaitForSingleObject(o.hEvent, 3000) == WAIT_OBJECT_0 && GetOverlappedResult(h, &o, &n, FALSE)); FILE_NOTIFY_INFORMATION *f = (void *)b; CHECK(n && f->Action == FILE_ACTION_ADDED && f->FileNameLength == 14 && !memcmp(f->FileName, L"new.txt", 14)); CloseHandle(h);
    CHECK(CreateHardLinkA("looked at\\same.txt", "looked at\\new.txt", 0)); CHECK(CreateSymbolicLinkA("looked at\\link.txt", "new.txt", 0)); WIN32_FIND_DATAA d; h = FindFirstFileA("looked at\\link.txt", &d); CHECK(h != INVALID_HANDLE_VALUE && (d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) && d.dwReserved0 == IO_REPARSE_TAG_SYMLINK); FindClose(h);
    h = CreateFileA("looked at\\same.txt", GENERIC_READ | DELETE, 7, 0, OPEN_EXISTING, 0, 0); FILE_STANDARD_INFO s; CHECK(GetFileInformationByHandleEx(h, FileStandardInfo, &s, sizeof s) && s.NumberOfLinks == 2 && !s.Directory); char rb[200] = {0}; FILE_RENAME_INFO *ri = (void *)rb; ri->FileNameLength = 30; memcpy(ri->FileName, L"looked at\\moved", 30); CHECK(SetFileInformationByHandle(h, FileRenameInfo, ri, sizeof rb) && GetFileAttributesA("looked at\\moved") != INVALID_FILE_ATTRIBUTES && MoveFileA("looked at\\moved", "looked at\\same.txt")); FILE_DISPOSITION_INFO g = {TRUE}; CHECK(SetFileInformationByHandle(h, FileDispositionInfo, &g, sizeof g)); CloseHandle(h); CHECK(GetFileAttributesA("looked at\\same.txt") == INVALID_FILE_ATTRIBUTES);
    CHECK(DeleteFileA("looked at\\link.txt") && GetFileAttributesA("looked at\\new.txt") != INVALID_FILE_ATTRIBUTES && DeleteFileA("looked at\\new.txt") && RemoveDirectoryA("looked at"));
    CHECK(GetVolumeInformationA("C:\\", 0, 0, 0, &n, 0, b, 100) && n == 255); SAME(b, "NTFS"); CHECK(GetVolumeNameForVolumeMountPointW(L"C:\\", w, 100) && !wcsncmp(w, L"\\\\?\\Volume{", 11)); WCHAR v[100]; h = FindFirstVolumeW(v, 100); CHECK(h != INVALID_HANDLE_VALUE && !wcscmp(v, w)); CHECK(FindNextVolumeW(h, v, 100)); CHECK(!({ while (FindNextVolumeW(h, v, 100)); 0; }) && GetLastError() == ERROR_NO_MORE_FILES); FindVolumeClose(h);
}

int main(int argc, char **argv) {
    if (argc > 1 && !strcmp(argv[1], "wait")) { Sleep(20000); return 0; }
    if (argc > 2 && !strcmp(argv[1], "say")) { DWORD n; WriteFile((HANDLE)(ULONG_PTR)atoi(argv[2]), "said", 4, &n, 0); return 0; }
    setvbuf(stdout, 0, _IONBF, 0);
    printf("registry\n"); registry();
    printf("numbers\n"); numbers();
    printf("surroundings\n"); surroundings();
    printf("pipes\n"); pipes();
    printf("network\n"); network();
    printf("others\n"); others();
    printf("prompt\n"); prompt();
    printf("times\n"); times();
    printf("folders\n"); folders();
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    return wrong ? 1 : 76;
}
