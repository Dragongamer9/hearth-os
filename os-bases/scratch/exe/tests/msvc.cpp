// Errors the way Microsoft's own compilers make them (clang writes the same): __try, and C++ that throws. No library of theirs: only what's asked of msvcrt.
extern "C" {
int printf(const char *, ...); void exit(int);
void __stdcall RaiseException(unsigned, unsigned, unsigned, const unsigned *);
int _fltused = 1;
void *type_info_table __asm__("??_7type_info@@6B@") = 0;
}
static int wrong = 0, gone = 0, order = 0;
#define CHECK(x) do { if (!(x)) { wrong++; printf("WRONG line %d: %s\n", __LINE__, #x); } } while (0)
struct Counts { int n; Counts(int n) : n(n) {} Counts(const Counts &o) : n(o.n) { } ~Counts() { gone += n; } };
struct Base { int b; virtual int what() { return 1; } };
struct Other { int o; };
struct Derived : Other, Base { int what() override { return 2; } };

__declspec(noinline) void deep(int k) { Counts a(1); if (k == 0) throw 42; if (k == 1) throw Derived(); if (k == 2) throw "text"; if (k == 3) throw Counts(100); deep(k - 10); }
__declspec(noinline) int take(int k) {
    Counts c(10);
    try { deep(k); } catch (int v) { return v; } catch (Base &b) { return b.what() * 100; } catch (const char *t) { return t[0]; }
    return -1;
}
__declspec(noinline) int twice() { try { try { deep(0); } catch (int) { throw; } } catch (int v) { return v + 1; } return -1; }
__declspec(noinline) int all() { try { deep(3); } catch (...) { return 7; } return -1; }

__declspec(noinline) int inside() { try { deep(0); } catch (int v) { try { deep(2); } catch (const char *t) { return v + t[0]; } } return -1; }
__declspec(noinline) int instead() { try { try { deep(3); } catch (Counts &c) { Counts d(1000); deep(0); } } catch (int v) { return v + 2; } return -1; }
static int filter(unsigned code) { order = order * 10 + 1; return code == 0xc0000005 || code == 0xe0000001; }
// (clang only guards calls in a __try, so what goes wrong is in one)
__declspec(noinline) int look(volatile int *p) { return *p; }
__declspec(noinline) int guarded(volatile int *p) {
    int r = 0;
    __try { __try { r = look(p); } __finally { order = order * 10 + 2; } } __except (filter(_exception_code())) { r = 55; order = order * 10 + 3; }
    return r;
}
__declspec(noinline) int passed() { __try { __try { RaiseException(0xe0000001, 0, 0, 0); } __except (0) { return 1; } } __except (filter(_exception_code())) { return 2; } return 3; }

extern "C" void start() {
    int v = 9;
    CHECK(guarded(&v) == 9 && order == 2); order = 0;
    printf("guarded\n");
    CHECK(guarded((int *)16) == 55 && order == 123); CHECK(passed() == 2);
    printf("caught\n");
    CHECK(take(0) == 42); CHECK(gone == 11); gone = 0;
    printf("by reference\n");
    CHECK(take(1) == 200 && take(2) == 't'); CHECK(gone == 22); gone = 0;
    printf("thrown again\n");
    CHECK(twice() == 43 && gone == 1); gone = 0; CHECK(all() == 7); CHECK(gone == 101); gone = 0;
    printf("inside a catch\n");
    CHECK(inside() == 42 + 't' && gone == 2); gone = 0; CHECK(instead() == 44); CHECK(gone == 1102);
    printf(wrong ? "%d WRONG\n" : "ALL RIGHT\n", wrong);
    exit(wrong ? 1 : 79);
}
