/* hearth-labwc-im: Hearth's input method on labwc (Mantel's Desktop Mode), for the keyboard that opens under the
 * text (approved Dec 1, 2026: docs/mockups/keyboard-under-the-text).
 *
 * labwc gives input methods zwp_input_method_v2 (wlroots' input-method-unstable-v2). Whenever a text field has the
 * keyboard (an app speaking text-input v3: GTK, Qt, Firefox, Chromium/Electron with Wayland IME on), labwc sends
 * activate; text sent here is committed into that field whole, any character (accents, other scripts, emoji).
 *
 * Where the text is: labwc puts an input method's popup right under the text cursor (above it when there's no room
 * below) and says where the cursor is inside the popup (text_input_rectangle), but a Wayland program never learns
 * where its own surfaces are on screen. So on "P" this shows a 4x4 popup of one exact colour for a moment, takes one
 * picture of the screen (grim, kept in memory only), finds that colour, and hides the popup again: the popup's place
 * plus the rectangle is the text cursor on screen. Mantel's keyboard then opens right under it.
 *
 * Socket: $XDG_RUNTIME_DIR/hearth/im.sock (folder 0700, socket 0600, only this user: SO_PEERCRED), the same commands
 * as hearth-kwin-im (hosts/linux/desktop/kwin-helpers), one line each, one line back:
 *   S                 "active 1 purpose P hint H" or "active 0 purpose 0 hint 0"
 *   T <text>          commit the text (%-escaped: %25 %0A %0D) into the active field: "ok", or "no" if none
 *   W                 watch: the state now, then a line "active ..." every time it changes
 *   P                 where the text cursor is: "at MX MY RX RY RW RH SW SH" (the popup's place in the screen
 *                     picture's pixels, the cursor's rectangle from it in logical pixels, the picture's size), or
 *                     "at none" (no field, no grim, not found)
 * It never reads the text fields (surrounding text is ignored) and keeps nothing.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "input-method-unstable-v2-client-protocol.h"

#define MAX_CLIENTS 16
#define MAX_LINE 65536
#define MARK 4                 /* the marker popup's size */
#define MR 0xfe                /* its colour: (254, 1, 254), which nothing on a desktop is likely to be exactly */
#define MG 0x01
#define MB 0xfe

struct client { int fd, watch, dead; size_t len; char buf[MAX_LINE]; };

static struct wl_display *display;
static struct wl_compositor *compositor;
static struct wl_shm *shm;
static struct wl_seat *seat;
static struct zwp_input_method_manager_v2 *manager;
static struct zwp_input_method_v2 *im;
static int active, pending_active;
static uint32_t purpose, hint, pending_purpose, pending_hint, serial;
static int gone;               /* unavailable: another input method has this seat */
static struct client *clients[MAX_CLIENTS];
static char sock_path[sizeof(((struct sockaddr_un *)0)->sun_path)];
/* the marker popup */
static struct wl_surface *mark_surf;
static struct zwp_input_popup_surface_v2 *mark_popup;
static struct wl_buffer *mark_buf;
static int rect_x, rect_y, rect_w, rect_h, rect_got;

static void say(struct client *c, const char *line) {
    size_t n = strlen(line);
    if (c->dead) return;
    while (n) {
        ssize_t w = send(c->fd, line, n, MSG_NOSIGNAL | MSG_DONTWAIT);
        if (w < 0) { if (errno == EINTR) continue; c->dead = 1; return; }
        line += w; n -= (size_t)w;
    }
}
static void state_line(char *out, size_t n) {
    snprintf(out, n, "active %d purpose %u hint %u\n", active, active ? purpose : 0, active ? hint : 0);
}
static void tell_watchers(void) {
    char line[96];
    state_line(line, sizeof line);
    for (int i = 0; i < MAX_CLIENTS; i++) if (clients[i] && clients[i]->watch) say(clients[i], line);
}

/* ------------------------------------------------------------------ input-method v2 (double-buffered: done applies) */
static void im_activate(void *d, struct zwp_input_method_v2 *m) { (void)d; (void)m; pending_active = 1; pending_purpose = 0; pending_hint = 0; }
static void im_deactivate(void *d, struct zwp_input_method_v2 *m) { (void)d; (void)m; pending_active = 0; }
static void im_surrounding(void *d, struct zwp_input_method_v2 *m, const char *t, uint32_t c, uint32_t a) { (void)d; (void)m; (void)t; (void)c; (void)a; }
static void im_cause(void *d, struct zwp_input_method_v2 *m, uint32_t c) { (void)d; (void)m; (void)c; }
static void im_content(void *d, struct zwp_input_method_v2 *m, uint32_t h, uint32_t p) { (void)d; (void)m; pending_hint = h; pending_purpose = p; }
static void im_done(void *d, struct zwp_input_method_v2 *m) {
    (void)d; (void)m;
    serial++;
    int changed = pending_active != active || pending_purpose != purpose || pending_hint != hint;
    active = pending_active; purpose = pending_purpose; hint = pending_hint;
    if (changed) { fprintf(stderr, "hearth-labwc-im: %s\n", active ? "a text field has the keyboard" : "no text field"); tell_watchers(); }
}
static void im_unavailable(void *d, struct zwp_input_method_v2 *m) {
    (void)d; (void)m;
    gone = 1;
    fprintf(stderr, "hearth-labwc-im: another input method has this seat\n");
}
static const struct zwp_input_method_v2_listener im_listener = {
    .activate = im_activate, .deactivate = im_deactivate, .surrounding_text = im_surrounding,
    .text_change_cause = im_cause, .content_type = im_content, .done = im_done, .unavailable = im_unavailable,
};

static void popup_rect(void *d, struct zwp_input_popup_surface_v2 *p, int32_t x, int32_t y, int32_t w, int32_t h) {
    (void)d; (void)p;
    rect_x = x; rect_y = y; rect_w = w; rect_h = h; rect_got = 1;
}
static const struct zwp_input_popup_surface_v2_listener popup_listener = { .text_input_rectangle = popup_rect };

static void reg_global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t version) {
    (void)d; (void)version;
    if (!strcmp(iface, zwp_input_method_manager_v2_interface.name) && !manager) manager = wl_registry_bind(r, name, &zwp_input_method_manager_v2_interface, 1);
    else if (!strcmp(iface, wl_compositor_interface.name) && !compositor) compositor = wl_registry_bind(r, name, &wl_compositor_interface, 4);
    else if (!strcmp(iface, wl_shm_interface.name) && !shm) shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    else if (!strcmp(iface, wl_seat_interface.name) && !seat) seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
}
static void reg_remove(void *d, struct wl_registry *r, uint32_t name) { (void)d; (void)r; (void)name; }
static const struct wl_registry_listener reg_listener = { .global = reg_global, .global_remove = reg_remove };

/* ------------------------------------------------------------------ where the text cursor is */
static struct wl_buffer *marker_buffer(void) {
    int stride = MARK * 4, size = stride * MARK;
    int fd = memfd_create("hearth-labwc-im-mark", MFD_CLOEXEC);
    if (fd < 0 || ftruncate(fd, size) < 0) { if (fd >= 0) close(fd); return NULL; }
    uint32_t *px = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (px == MAP_FAILED) { close(fd); return NULL; }
    for (int i = 0; i < MARK * MARK; i++) px[i] = 0xff000000u | (MR << 16) | (MG << 8) | MB;
    munmap(px, size);
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, size);
    struct wl_buffer *b = wl_shm_pool_create_buffer(pool, 0, MARK, MARK, stride, WL_SHM_FORMAT_ARGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
    return b;
}

/* One picture of the whole screen from grim (binary PPM on stdout), searched for the marker's colour. */
static int find_marker(int *mx, int *my, int *sw, int *sh) {
    FILE *f = popen("grim -t ppm - 2>/dev/null", "r");
    if (!f) return 0;
    int w = 0, h = 0, maxv = 0, found = 0;
    char magic[3] = { 0 };
    if (fscanf(f, "%2s %d %d %d", magic, &w, &h, &maxv) == 4 && !strcmp(magic, "P6") && maxv == 255 && w > 0 && h > 0) {
        fgetc(f);
        size_t row = (size_t)w * 3;
        unsigned char *line = malloc(row);
        for (int y = 0; line && y < h; y++) {
            if (fread(line, 1, row, f) != row) break;
            if (found) continue;   /* read the rest so grim isn't cut off */
            for (int x = 0; x < w; x++) {
                unsigned char *p = line + (size_t)x * 3;
                if (p[0] == MR && p[1] == MG && p[2] == MB) { *mx = x; *my = y; found = 1; break; }
            }
        }
        free(line);
        *sw = w; *sh = h;
    }
    pclose(f);
    return found;
}

static void locate(struct client *c) {
    char out[128];
    if (!active || !im || !compositor || !shm) { say(c, "at none\n"); return; }
    if (!mark_buf) mark_buf = marker_buffer();
    if (!mark_buf) { say(c, "at none\n"); return; }
    mark_surf = wl_compositor_create_surface(compositor);
    mark_popup = zwp_input_method_v2_get_input_popup_surface(im, mark_surf);
    zwp_input_popup_surface_v2_add_listener(mark_popup, &popup_listener, NULL);
    rect_got = 0;
    wl_surface_attach(mark_surf, mark_buf, 0, 0);
    wl_surface_damage(mark_surf, 0, 0, MARK, MARK);
    wl_surface_commit(mark_surf);
    wl_display_roundtrip(display);
    wl_display_roundtrip(display);
    struct timespec ts = { 0, 60 * 1000000 };   /* a frame or two for labwc to draw it */
    nanosleep(&ts, NULL);
    int mx = 0, my = 0, sw = 0, sh = 0;
    int ok = find_marker(&mx, &my, &sw, &sh);
    zwp_input_popup_surface_v2_destroy(mark_popup);
    wl_surface_destroy(mark_surf);
    mark_popup = NULL; mark_surf = NULL;
    wl_display_roundtrip(display);
    if (!ok || !rect_got) { say(c, "at unknown\n"); return; }
    /* "at MX MY RX RY RW RH SW SH": the marker's top-left in the picture's pixels (the popup's place), the text
     * cursor's rectangle from the popup in logical pixels, and the picture's size; the caller turns both into its own
     * units (the picture's pixels over the screen's logical size is the scale). */
    snprintf(out, sizeof out, "at %d %d %d %d %d %d %d %d\n", mx, my, rect_x, rect_y, rect_w, rect_h, sw, sh);
    say(c, out);
}

/* ------------------------------------------------------------------ the socket */
static int unpct(char *s) {
    char *o = s;
    for (char *p = s; *p; p++) {
        if (*p == '%' && p[1] && p[2]) {
            char hx[3] = { p[1], p[2], 0 }, *end;
            long v = strtol(hx, &end, 16);
            if (*end) return -1;
            *o++ = (char)v; p += 2;
        } else *o++ = *p;
    }
    *o = 0;
    return (int)(o - s);
}

static void command(struct client *c, char *line) {
    char out[96];
    if (line[0] == 'S' && (line[1] == 0 || line[1] == ' ')) { state_line(out, sizeof out); say(c, out); }
    else if (line[0] == 'W' && line[1] == 0) { c->watch = 1; state_line(out, sizeof out); say(c, out); }
    else if (line[0] == 'P' && line[1] == 0) locate(c);
    else if (line[0] == 'T' && line[1] == ' ') {
        if (unpct(line + 2) < 0) { say(c, "error bad-escape\n"); return; }
        if (!active || !im) { say(c, "no\n"); return; }
        zwp_input_method_v2_commit_string(im, line + 2);
        zwp_input_method_v2_commit(im, serial);
        wl_display_roundtrip(display);
        say(c, active ? "ok\n" : "no\n");
    } else say(c, "error unknown-command\n");
}

static int same_user(int fd) {
    struct ucred cr;
    socklen_t n = sizeof cr;
    return getsockopt(fd, SOL_SOCKET, SO_PEERCRED, &cr, &n) == 0 && cr.uid == getuid();
}
static int listen_socket(void) {
    const char *rt = getenv("XDG_RUNTIME_DIR");
    if (!rt || !*rt) return -1;
    char dir[sizeof sock_path];
    if (snprintf(dir, sizeof dir, "%s/hearth", rt) >= (int)sizeof dir) return -1;
    mkdir(dir, 0700); chmod(dir, 0700);
    if (snprintf(sock_path, sizeof sock_path, "%s/im.sock", dir) >= (int)sizeof sock_path) return -1;
    int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (fd < 0) return -1;
    struct sockaddr_un a = { .sun_family = AF_UNIX };
    strcpy(a.sun_path, sock_path);
    unlink(sock_path);
    if (bind(fd, (struct sockaddr *)&a, sizeof a) < 0 || listen(fd, 8) < 0) { close(fd); return -1; }
    chmod(sock_path, 0600);
    return fd;
}

static volatile sig_atomic_t stop;
static void on_signal(int s) { (void)s; stop = 1; }

int main(void) {
    signal(SIGTERM, on_signal); signal(SIGINT, on_signal); signal(SIGPIPE, SIG_IGN);
    /* Ends with the Mantel that started it: one left running by a Mantel that crashed or was updated kept the seat,
     * and the next Mantel's keyboard couldn't find the text (Dec 12, 2026). */
    pid_t parent = getppid();
    prctl(PR_SET_PDEATHSIG, SIGTERM);
    if (getppid() != parent || parent == 1) return 0;
    display = wl_display_connect(NULL);
    if (!display) { fprintf(stderr, "hearth-labwc-im: can't reach the compositor\n"); return 1; }
    struct wl_registry *reg = wl_display_get_registry(display);
    wl_registry_add_listener(reg, &reg_listener, NULL);
    wl_display_roundtrip(display);
    if (!manager || !seat) { fprintf(stderr, "hearth-labwc-im: no zwp_input_method_manager_v2 here (labwc 0.8 or newer has it)\n"); return 2; }
    im = zwp_input_method_manager_v2_get_input_method(manager, seat);
    zwp_input_method_v2_add_listener(im, &im_listener, NULL);
    wl_display_roundtrip(display);
    if (gone) return 3;
    int lfd = listen_socket();
    if (lfd < 0) { fprintf(stderr, "hearth-labwc-im: can't make %s: %s\n", sock_path, strerror(errno)); return 1; }
    fprintf(stderr, "hearth-labwc-im: ready (%s)\n", sock_path);
    while (!stop && !gone) {
        struct pollfd p[2 + MAX_CLIENTS];
        int map[2 + MAX_CLIENTS], n = 0;
        p[n].fd = wl_display_get_fd(display); p[n].events = POLLIN; map[n++] = -1;
        p[n].fd = lfd; p[n].events = POLLIN; map[n++] = -2;
        for (int i = 0; i < MAX_CLIENTS; i++) {
            if (clients[i] && clients[i]->dead) { close(clients[i]->fd); free(clients[i]); clients[i] = NULL; }
            if (clients[i]) { p[n].fd = clients[i]->fd; p[n].events = POLLIN; map[n++] = i; }
        }
        while (wl_display_prepare_read(display) != 0) wl_display_dispatch_pending(display);
        wl_display_flush(display);
        if (poll(p, n, -1) < 0) { wl_display_cancel_read(display); if (errno == EINTR) continue; break; }
        if (p[0].revents & POLLIN) { if (wl_display_read_events(display) < 0) break; }
        else wl_display_cancel_read(display);
        if (p[0].revents & (POLLERR | POLLHUP)) break;
        if (wl_display_dispatch_pending(display) < 0) break;
        for (int k = 1; k < n; k++) {
            if (!(p[k].revents & (POLLIN | POLLHUP | POLLERR))) continue;
            if (map[k] == -2) {
                int cfd = accept4(lfd, NULL, NULL, SOCK_CLOEXEC);
                if (cfd < 0) continue;
                int slot = -1;
                for (int i = 0; i < MAX_CLIENTS; i++) if (!clients[i]) { slot = i; break; }
                if (slot < 0 || !same_user(cfd)) { close(cfd); continue; }
                clients[slot] = calloc(1, sizeof(struct client));
                if (!clients[slot]) { close(cfd); continue; }
                clients[slot]->fd = cfd;
                continue;
            }
            struct client *c = clients[map[k]];
            if (!c) continue;
            ssize_t r = recv(c->fd, c->buf + c->len, sizeof c->buf - 1 - c->len, MSG_DONTWAIT);
            if (r < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) continue;
            if (r <= 0) { if (r < 0 && errno == EINTR) continue; close(c->fd); free(c); clients[map[k]] = NULL; continue; }
            c->len += (size_t)r; c->buf[c->len] = 0;
            char *nl;
            while ((nl = memchr(c->buf, '\n', c->len))) {
                *nl = 0;
                command(c, c->buf);
                size_t used = (size_t)(nl - c->buf) + 1;
                memmove(c->buf, nl + 1, c->len - used);
                c->len -= used; c->buf[c->len] = 0;
            }
            if (c->dead || c->len >= sizeof c->buf - 1) { close(c->fd); free(c); clients[map[k]] = NULL; }
        }
    }
    unlink(sock_path);
    return 0;
}
