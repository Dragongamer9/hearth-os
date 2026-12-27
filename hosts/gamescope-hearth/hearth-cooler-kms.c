/* hearth-cooler-kms: shows Hearth Cooler Screen's pictures on the cooler's own screen while Steam's Game Mode runs
 * (hosts/gamescope-hearth/README.md). Hearth's gamescope leases it the cooler's screen and starts it:
 *
 *   hearth-cooler-kms --lease-fd 3 --connector DP-3 [--frame PATH]
 *
 * The picture is what `hearth-cooler-screen-app --show` writes in Game Mode: $XDG_RUNTIME_DIR/hearth/cooler-frame,
 * 640 x 480, 4 bytes a pixel in the screen's own order (B, G, R, X), replaced whole (written aside, then renamed).
 * It's shown when it changes and only then: the helper sleeps in poll() on inotify, so it uses no CPU at rest. It takes
 * no input and no focus (it never opens an input device or a window). It ends when gamescope ends: SIGTERM from
 * gamescope (and PR_SET_PDEATHSIG), or the lease taken back. While it shows pictures it writes
 * cooler-frame.taken (the time, at most every 5 s) so the app can say the cooler's screen is showing.
 *
 * In Desktop Mode (Dec 27, 2026: "have it where an AIO screen can't be used by apps, mouse etc") Hearth Cooler Screen
 * starts it itself, and it asks the desktop for the screen (wp_drm_lease_device_v1, what VR headsets use; labwc and
 * Firebox lend any screen that way):
 *
 *   hearth-cooler-kms --wayland --connector DP-3 [--frame PATH]
 *   hearth-cooler-kms --offers [--connector DP-3]      which screens the desktop would lend; asks for none, changes nothing
 *
 * While it's lent, the screen isn't part of the desktop: no pointer, window, game or screenshot can get there. It runs
 * apart from the app (so the app starting again changes nothing), writes cooler-frame.leased (the screen, its own process) once it
 * draws, goes black when no picture came for a minute (never an old one as if it were now), turns the screen off while
 * cooler-frame.off is there, and ends when the desktop does or takes the screen back.
 * It ends with 3: the desktop doesn't lend that screen; 4: it (or the graphics driver) said no; 1: it couldn't draw.
 *
 * For CI (vkms, a virtual graphics card): --card /dev/dri/cardN uses the card itself instead of a lease, --once shows
 * the picture there is and ends, --dump FILE writes what's on the screen as a PPM after checking the screen's plane
 * really shows it. Only libdrm and libc. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <sys/inotify.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <drm_fourcc.h>
#include <xf86drm.h>
#include <xf86drmMode.h>

#ifdef HEARTH_WAYLAND
#include <wayland-client.h>
#include "drm-lease-v1-client-protocol.h"
#endif

#define FW 640
#define FH 480

static void say( const char *fmt, ... ) __attribute__( ( format( printf, 1, 2 ) ) );
#include <stdarg.h>
static void say( const char *fmt, ... )
{
	va_list ap;
	va_start( ap, fmt );
	fprintf( stderr, "hearth-cooler-kms: " );
	vfprintf( stderr, fmt, ap );
	fprintf( stderr, "\n" );
	va_end( ap );
}

struct buf
{
	uint32_t handle, pitch, fb;
	uint64_t size;
	uint8_t *map;
};

struct kms
{
	int fd;
	uint32_t conn, crtc, plane, mode_blob;
	drmModeModeInfo mode;
	struct buf b[ 2 ];
	int front;
};

static uint32_t prop_id( int fd, uint32_t obj, uint32_t type, const char *name )
{
	uint32_t id = 0;
	drmModeObjectProperties *props = drmModeObjectGetProperties( fd, obj, type );
	if ( !props )
		return 0;
	for ( uint32_t i = 0; i < props->count_props && !id; i++ )
	{
		drmModePropertyRes *p = drmModeGetProperty( fd, props->props[ i ] );
		if ( p && strcmp( p->name, name ) == 0 )
			id = p->prop_id;
		drmModeFreeProperty( p );
	}
	drmModeFreeObjectProperties( props );
	return id;
}

static int plane_type( int fd, uint32_t plane )
{
	int t = -1;
	drmModeObjectProperties *props = drmModeObjectGetProperties( fd, plane, DRM_MODE_OBJECT_PLANE );
	if ( !props )
		return -1;
	for ( uint32_t i = 0; i < props->count_props; i++ )
	{
		drmModePropertyRes *p = drmModeGetProperty( fd, props->props[ i ] );
		if ( p && strcmp( p->name, "type" ) == 0 )
			t = (int)props->prop_values[ i ];
		drmModeFreeProperty( p );
	}
	drmModeFreeObjectProperties( props );
	return t;
}

/* 640 x 480 if the screen has it (the cooler's own size), else its preferred mode. */
static int pick_mode( const drmModeConnector *c, drmModeModeInfo *out )
{
	int pref = -1;
	for ( int i = 0; i < c->count_modes; i++ )
	{
		if ( c->modes[ i ].hdisplay == FW && c->modes[ i ].vdisplay == FH )
		{
			*out = c->modes[ i ];
			return 0;
		}
		if ( pref < 0 && ( c->modes[ i ].type & DRM_MODE_TYPE_PREFERRED ) )
			pref = i;
	}
	if ( c->count_modes == 0 )
		return -1;
	*out = c->modes[ pref < 0 ? 0 : pref ];
	return 0;
}

static int find( struct kms *k, const char *want )
{
	drmModeRes *res = drmModeGetResources( k->fd );
	if ( !res )
	{
		say( "the screen's resources can't be read (%s)", strerror( errno ) );
		return -1;
	}
	drmModeConnector *conn = NULL;
	for ( int i = 0; i < res->count_connectors && !conn; i++ )
	{
		drmModeConnector *c = drmModeGetConnector( k->fd, res->connectors[ i ] );
		if ( !c )
			continue;
		const char *t = drmModeGetConnectorTypeName( c->connector_type );
		char n[ 32 ];
		snprintf( n, sizeof( n ), "%s-%u", t ? t : "Unknown", c->connector_type_id );
		if ( !want || !*want || strcmp( n, want ) == 0 )
			conn = c;
		else
			drmModeFreeConnector( c );
	}
	if ( !conn )
	{
		say( "%s isn't in what was given", want ? want : "the screen" );
		drmModeFreeResources( res );
		return -1;
	}
	k->conn = conn->connector_id;
	if ( pick_mode( conn, &k->mode ) < 0 )
	{
		say( "%s has no modes (not connected?)", want ? want : "the screen" );
		drmModeFreeConnector( conn );
		drmModeFreeResources( res );
		return -1;
	}
	uint32_t possible = drmModeConnectorGetPossibleCrtcs( k->fd, conn );
	int ci = -1;
	for ( int i = 0; i < res->count_crtcs && i < 32; i++ )
		if ( possible & ( 1u << i ) )
		{
			ci = i;
			break;
		}
	/* a lease's own resources list only what was leased; its CRTC is then the only one */
	if ( ci < 0 && res->count_crtcs == 1 )
		ci = 0;
	drmModeFreeConnector( conn );
	if ( ci < 0 )
	{
		say( "no display engine for it" );
		drmModeFreeResources( res );
		return -1;
	}
	k->crtc = res->crtcs[ ci ];
	drmModeFreeResources( res );
	drmModePlaneRes *pr = drmModeGetPlaneResources( k->fd );
	if ( pr )
	{
		for ( uint32_t i = 0; i < pr->count_planes && !k->plane; i++ )
		{
			drmModePlane *p = drmModeGetPlane( k->fd, pr->planes[ i ] );
			if ( p && ( p->possible_crtcs & ( 1u << ci ) ) && plane_type( k->fd, p->plane_id ) == DRM_PLANE_TYPE_PRIMARY )
				k->plane = p->plane_id;
			drmModeFreePlane( p );
		}
		drmModeFreePlaneResources( pr );
	}
	if ( !k->plane )
	{
		say( "no picture plane for it" );
		return -1;
	}
	return 0;
}

static int make_buf( int fd, uint32_t w, uint32_t h, struct buf *b )
{
	struct drm_mode_create_dumb c = { .height = h, .width = w, .bpp = 32 };
	if ( drmIoctl( fd, DRM_IOCTL_MODE_CREATE_DUMB, &c ) < 0 )
		return -1;
	b->handle = c.handle;
	b->pitch = c.pitch;
	b->size = c.size;
	uint32_t handles[ 4 ] = { b->handle }, pitches[ 4 ] = { b->pitch }, offsets[ 4 ] = { 0 };
	if ( drmModeAddFB2( fd, w, h, DRM_FORMAT_XRGB8888, handles, pitches, offsets, &b->fb, 0 ) < 0 )
		return -1;
	struct drm_mode_map_dumb m = { .handle = b->handle };
	if ( drmIoctl( fd, DRM_IOCTL_MODE_MAP_DUMB, &m ) < 0 )
		return -1;
	b->map = mmap( NULL, b->size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, (off_t)m.offset );
	if ( b->map == MAP_FAILED )
	{
		b->map = NULL;
		return -1;
	}
	memset( b->map, 0, b->size );
	return 0;
}

/* The picture (640 x 480 B,G,R,X) into a buffer of the mode's size, scaled by nearest pixel when it differs. */
static void fill( const struct kms *k, struct buf *b, const uint8_t *src )
{
	uint32_t w = k->mode.hdisplay, h = k->mode.vdisplay;
	for ( uint32_t y = 0; y < h; y++ )
	{
		uint32_t sy = y * FH / h;
		uint32_t *row = (uint32_t *)( b->map + (size_t)y * b->pitch );
		const uint32_t *srow = (const uint32_t *)( src + (size_t)sy * FW * 4 );
		if ( w == FW )
			memcpy( row, srow, FW * 4 );
		else
			for ( uint32_t x = 0; x < w; x++ )
				row[ x ] = srow[ x * FW / w ];
	}
}

static int commit( struct kms *k, uint32_t fb, int modeset )
{
	drmModeAtomicReq *r = drmModeAtomicAlloc();
	if ( !r )
		return -ENOMEM;
	uint32_t P = DRM_MODE_OBJECT_PLANE;
	if ( modeset )
	{
		drmModeAtomicAddProperty( r, k->conn, prop_id( k->fd, k->conn, DRM_MODE_OBJECT_CONNECTOR, "CRTC_ID" ), k->crtc );
		drmModeAtomicAddProperty( r, k->crtc, prop_id( k->fd, k->crtc, DRM_MODE_OBJECT_CRTC, "MODE_ID" ), k->mode_blob );
		drmModeAtomicAddProperty( r, k->crtc, prop_id( k->fd, k->crtc, DRM_MODE_OBJECT_CRTC, "ACTIVE" ), 1 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "CRTC_ID" ), k->crtc );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "SRC_X" ), 0 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "SRC_Y" ), 0 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "SRC_W" ), (uint64_t)k->mode.hdisplay << 16 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "SRC_H" ), (uint64_t)k->mode.vdisplay << 16 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "CRTC_X" ), 0 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "CRTC_Y" ), 0 );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "CRTC_W" ), k->mode.hdisplay );
		drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "CRTC_H" ), k->mode.vdisplay );
	}
	drmModeAtomicAddProperty( r, k->plane, prop_id( k->fd, k->plane, P, "FB_ID" ), fb );
	int ret = drmModeAtomicCommit( k->fd, r, modeset ? DRM_MODE_ATOMIC_ALLOW_MODESET : 0, NULL );
	drmModeAtomicFree( r );
	return ret < 0 ? -errno : 0;
}

/* The screen off (or on again, with the picture it had). */
static int power( struct kms *k, int on )
{
	if ( on )
		return commit( k, k->b[ k->front ].fb, 1 );
	drmModeAtomicReq *r = drmModeAtomicAlloc();
	if ( !r )
		return -ENOMEM;
	drmModeAtomicAddProperty( r, k->crtc, prop_id( k->fd, k->crtc, DRM_MODE_OBJECT_CRTC, "ACTIVE" ), 0 );
	int ret = drmModeAtomicCommit( k->fd, r, DRM_MODE_ATOMIC_ALLOW_MODESET, NULL );
	drmModeAtomicFree( r );
	return ret < 0 ? -errno : 0;
}

/* How long the PC has slept since it started, in ms (it changes when the PC wakes up). */
static long long slept( void )
{
	struct timespec b, m;
	clock_gettime( CLOCK_BOOTTIME, &b );
	clock_gettime( CLOCK_MONOTONIC, &m );
	return ( b.tv_sec - m.tv_sec ) * 1000LL + ( b.tv_nsec - m.tv_nsec ) / 1000000;
}

/* Is the screen's display engine running? (After sleep it may not be, and pictures would go nowhere.) */
static int is_on( const struct kms *k )
{
	uint64_t v = 1;
	drmModeObjectProperties *props = drmModeObjectGetProperties( k->fd, k->crtc, DRM_MODE_OBJECT_CRTC );
	uint32_t id = prop_id( k->fd, k->crtc, DRM_MODE_OBJECT_CRTC, "ACTIVE" );
	if ( !props )
		return 1;
	for ( uint32_t i = 0; i < props->count_props; i++ )
		if ( props->props[ i ] == id )
			v = props->prop_values[ i ];
	drmModeFreeObjectProperties( props );
	return v != 0;
}

#ifdef HEARTH_WAYLAND
/* ---- the screen lent by the desktop (wp_drm_lease_device_v1) */
#define MAX_OFFERS 32
struct offer
{
	struct wp_drm_lease_connector_v1 *c;
	struct wp_drm_lease_device_v1 *dev;
	char name[ 64 ], about[ 128 ];
};
struct lend
{
	struct wl_display *dpy;
	struct wp_drm_lease_device_v1 *dev[ 8 ];
	int ndev, fd, finished;
	struct offer o[ MAX_OFFERS ];
	int n;
};

static void c_name( void *d, struct wp_drm_lease_connector_v1 *c, const char *name )
{
	(void)c;
	snprintf( ( (struct offer *)d )->name, sizeof( ( (struct offer *)d )->name ), "%s", name );
}
static void c_about( void *d, struct wp_drm_lease_connector_v1 *c, const char *t )
{
	(void)c;
	snprintf( ( (struct offer *)d )->about, sizeof( ( (struct offer *)d )->about ), "%s", t );
}
static void c_id( void *d, struct wp_drm_lease_connector_v1 *c, uint32_t id ) { (void)d; (void)c; (void)id; }
static void c_done( void *d, struct wp_drm_lease_connector_v1 *c ) { (void)d; (void)c; }
static void c_gone( void *d, struct wp_drm_lease_connector_v1 *c ) { (void)c; ( (struct offer *)d )->name[ 0 ] = 0; }
static const struct wp_drm_lease_connector_v1_listener connector_events = {
	.name = c_name, .description = c_about, .connector_id = c_id, .done = c_done, .withdrawn = c_gone };

static void d_fd( void *d, struct wp_drm_lease_device_v1 *v, int32_t fd ) { (void)d; (void)v; close( fd ); }
static void d_connector( void *d, struct wp_drm_lease_device_v1 *v, struct wp_drm_lease_connector_v1 *c )
{
	struct lend *l = d;
	if ( l->n >= MAX_OFFERS )
		return;
	struct offer *o = &l->o[ l->n++ ];
	o->c = c;
	o->dev = v;
	wp_drm_lease_connector_v1_add_listener( c, &connector_events, o );
}
static void d_done( void *d, struct wp_drm_lease_device_v1 *v ) { (void)d; (void)v; }
static void d_released( void *d, struct wp_drm_lease_device_v1 *v ) { (void)d; (void)v; }
static const struct wp_drm_lease_device_v1_listener device_events = {
	.drm_fd = d_fd, .connector = d_connector, .done = d_done, .released = d_released };

static void l_fd( void *d, struct wp_drm_lease_v1 *v, int32_t fd ) { (void)v; ( (struct lend *)d )->fd = fd; }
static void l_finished( void *d, struct wp_drm_lease_v1 *v ) { (void)v; ( (struct lend *)d )->finished = 1; }
static const struct wp_drm_lease_v1_listener lease_events = { .lease_fd = l_fd, .finished = l_finished };

static void r_global( void *d, struct wl_registry *r, uint32_t name, const char *what, uint32_t version )
{
	struct lend *l = d;
	(void)version;
	if ( strcmp( what, wp_drm_lease_device_v1_interface.name ) == 0 && l->ndev < 8 )
	{
		struct wp_drm_lease_device_v1 *v = wl_registry_bind( r, name, &wp_drm_lease_device_v1_interface, 1 );
		l->dev[ l->ndev++ ] = v;
		wp_drm_lease_device_v1_add_listener( v, &device_events, l );
	}
}
static void r_remove( void *d, struct wl_registry *r, uint32_t name ) { (void)d; (void)r; (void)name; }
static const struct wl_registry_listener registry_events = { .global = r_global, .global_remove = r_remove };

/* What the desktop lends: 0, or the exit code. */
static int lend_open( struct lend *l )
{
	l->fd = -1;
	l->dpy = wl_display_connect( NULL );
	if ( !l->dpy )
	{
		say( "no Wayland desktop (%s)", strerror( errno ) );
		return 3;
	}
	wl_registry_add_listener( wl_display_get_registry( l->dpy ), &registry_events, l );
	/* the globals; each device's screens; each screen's name */
	for ( int i = 0; i < 3; i++ )
		if ( wl_display_roundtrip( l->dpy ) < 0 )
			return 3;
	return 0;
}

static int lend_take( struct lend *l, const char *want )
{
	struct offer *o = NULL;
	for ( int i = 0; i < l->n && !o; i++ )
		if ( l->o[ i ].name[ 0 ] && strcmp( l->o[ i ].name, want ) == 0 )
			o = &l->o[ i ];
	if ( !o )
	{
		say( "the desktop doesn't lend %s (%d graphics cards that lend, %d screens)", want, l->ndev, l->n );
		return 3;
	}
	struct wp_drm_lease_request_v1 *rq = wp_drm_lease_device_v1_create_lease_request( o->dev );
	wp_drm_lease_request_v1_request_connector( rq, o->c );
	struct wp_drm_lease_v1 *lease = wp_drm_lease_request_v1_submit( rq );
	wp_drm_lease_v1_add_listener( lease, &lease_events, l );
	while ( l->fd < 0 && !l->finished )
		if ( wl_display_dispatch( l->dpy ) < 0 )
			return 3;
	if ( l->fd < 0 )
	{
		say( "%s wasn't lent: the desktop or the graphics driver said no", want );
		return 4;
	}
	return 0;
}
#endif

static uint8_t *read_frame( const char *path )
{
	int fd = open( path, O_RDONLY | O_CLOEXEC );
	if ( fd < 0 )
		return NULL;
	uint8_t *p = malloc( FW * FH * 4 );
	size_t got = 0;
	while ( p && got < FW * FH * 4 )
	{
		ssize_t n = read( fd, p + got, FW * FH * 4 - got );
		if ( n <= 0 )
			break;
		got += (size_t)n;
	}
	close( fd );
	if ( !p || got != FW * FH * 4 )
	{
		free( p );
		return NULL;
	}
	return p;
}

/* FRAME.leased says which screen is held and by which process (none: it isn't there). */
static void mark_leased( const char *frame, const char *name )
{
	char path[ 4200 ];
	snprintf( path, sizeof( path ), "%s.leased", frame );
	if ( !name )
	{
		unlink( path );
		return;
	}
	FILE *f = fopen( path, "we" );
	if ( f )
	{
		fprintf( f, "%s\n%d\n", name, (int)getpid() );
		fclose( f );
	}
}

static int asked_off( const char *frame )
{
	char path[ 4200 ];
	snprintf( path, sizeof( path ), "%s.off", frame );
	return access( path, F_OK ) == 0;
}

static void mark_taken( const char *frame )
{
	char *path = NULL, *tmp = NULL;
	if ( asprintf( &path, "%s.taken", frame ) < 0 )
		return;
	if ( asprintf( &tmp, "%s.taken.tmp", frame ) < 0 )
	{
		free( path );
		return;
	}
	FILE *f = fopen( tmp, "we" );
	if ( f )
	{
		fprintf( f, "%lld\n", (long long)time( NULL ) );
		if ( fclose( f ) == 0 )
			rename( tmp, path );
	}
	free( path );
	free( tmp );
}

static int dump( const struct kms *k, const char *out )
{
	drmModePlane *p = drmModeGetPlane( k->fd, k->plane );
	if ( !p )
		return -1;
	uint32_t on = p->fb_id;
	drmModeFreePlane( p );
	const struct buf *b = &k->b[ k->front ];
	if ( on != b->fb )
	{
		say( "the screen's plane shows framebuffer %u, not ours (%u)", on, b->fb );
		return -1;
	}
	FILE *f = fopen( out, "wb" );
	if ( !f )
		return -1;
	fprintf( f, "P6\n%u %u\n255\n", k->mode.hdisplay, k->mode.vdisplay );
	for ( uint32_t y = 0; y < k->mode.vdisplay; y++ )
		for ( uint32_t x = 0; x < k->mode.hdisplay; x++ )
		{
			const uint8_t *px = b->map + (size_t)y * b->pitch + x * 4;
			uint8_t rgb[ 3 ] = { px[ 2 ], px[ 1 ], px[ 0 ] };
			fwrite( rgb, 1, 3, f );
		}
	fclose( f );
	say( "on the screen: framebuffer %u (%ux%u), written to %s", on, k->mode.hdisplay, k->mode.vdisplay, out );
	return 0;
}

static volatile sig_atomic_t stop;
#ifdef HEARTH_WAYLAND
static void on_term( int s ) { (void)s; stop = 1; }
#endif

int main( int argc, char **argv )
{
	int lease_fd = -1, once = 0, wayland = 0, offers = 0, cant = 0;
	const char *card = NULL, *want = NULL, *frame = NULL, *dumpto = NULL;
	for ( int i = 1; i < argc; i++ )
	{
		const char *a = argv[ i ], *v = i + 1 < argc ? argv[ i + 1 ] : NULL;
		if ( !strcmp( a, "--lease-fd" ) && v ) { lease_fd = atoi( v ); i++; }
		else if ( !strcmp( a, "--card" ) && v ) { card = v; i++; }
		else if ( !strcmp( a, "--connector" ) && v ) { want = v; i++; }
		else if ( !strcmp( a, "--frame" ) && v ) { frame = v; i++; }
		else if ( !strcmp( a, "--dump" ) && v ) { dumpto = v; i++; }
		else if ( !strcmp( a, "--once" ) ) once = 1;
		else if ( !strcmp( a, "--wayland" ) ) wayland = 1;
		else if ( !strcmp( a, "--offers" ) ) offers = 1;
		else if ( !strcmp( a, "--cant-draw" ) ) cant = 1; /* CI: as if the card refused */
		else if ( !strcmp( a, "--version" ) ) { puts( "hearth-cooler-kms 2" ); return 0; }
		else { say( "usage: --wayland | --lease-fd N | --card PATH, --connector NAME [--frame PATH] [--once] [--dump FILE]; or --offers" ); return 2; }
	}
	char framebuf[ 4096 ];
	if ( !frame )
	{
		const char *rt = getenv( "XDG_RUNTIME_DIR" );
		snprintf( framebuf, sizeof( framebuf ), "%s/hearth/cooler-frame", rt && *rt ? rt : "/tmp" );
		frame = framebuf;
	}
	struct kms k = { .fd = -1 };
	int wfd = -1;
#ifdef HEARTH_WAYLAND
	static struct lend l;
	if ( wayland || offers )
	{
		int no = wayland && !want ? 2 : lend_open( &l );
		if ( no )
			return no;
		if ( offers )
		{
			int found = 0;
			for ( int i = 0; i < l.n; i++ )
				if ( l.o[ i ].name[ 0 ] && ( !want || strcmp( want, l.o[ i ].name ) == 0 ) )
				{
					printf( "%s\t%s\n", l.o[ i ].name, l.o[ i ].about );
					found = 1;
				}
			return found ? 0 : 3;
		}
		no = lend_take( &l, want );
		if ( no )
			return no;
		lease_fd = l.fd;
		wfd = wl_display_get_fd( l.dpy );
		/* a stop takes the mark away first (the desktop gets the screen back when this ends) */
		struct sigaction sa = { .sa_handler = on_term };
		sigaction( SIGTERM, &sa, NULL );
		sigaction( SIGINT, &sa, NULL );
	}
#else
	if ( wayland || offers )
	{
		say( "made without Wayland" );
		return 2;
	}
#endif
	if ( card )
		k.fd = open( card, O_RDWR | O_CLOEXEC );
	else if ( lease_fd >= 0 )
	{
		k.fd = lease_fd;
		fcntl( k.fd, F_SETFD, FD_CLOEXEC );
	}
	if ( k.fd < 0 )
	{
		say( "no screen given (%s)", strerror( errno ) );
		return 2;
	}
	pid_t parent = getppid();
	if ( drmSetClientCap( k.fd, DRM_CLIENT_CAP_UNIVERSAL_PLANES, 1 ) || drmSetClientCap( k.fd, DRM_CLIENT_CAP_ATOMIC, 1 ) )
	{
		say( "the graphics card has no atomic modesetting" );
		return 1;
	}
	if ( find( &k, want ) < 0 )
		return 1;
	if ( drmModeCreatePropertyBlob( k.fd, &k.mode, sizeof( k.mode ), &k.mode_blob ) < 0 ||
		make_buf( k.fd, k.mode.hdisplay, k.mode.vdisplay, &k.b[ 0 ] ) < 0 ||
		make_buf( k.fd, k.mode.hdisplay, k.mode.vdisplay, &k.b[ 1 ] ) < 0 )
	{
		say( "couldn't make the screen's buffers (%s)", strerror( errno ) );
		return 1;
	}
	/* the screen on, black, until the first picture */
	int r = cant ? -EINVAL : commit( &k, k.b[ 0 ].fb, 1 );
	if ( r < 0 )
	{
		say( "couldn't turn %s on (%s)", want ? want : "the screen", strerror( -r ) );
		return 1;
	}
	k.front = 0;
	say( "%s on at %ux%u", want ? want : "the screen", k.mode.hdisplay, k.mode.vdisplay );

	/* watch the picture's folder (made if it isn't there yet) */
	char dir[ 4096 ];
	snprintf( dir, sizeof( dir ), "%s", frame );
	char *slash = strrchr( dir, '/' );
	const char *base = frame;
	if ( slash )
	{
		*slash = 0;
		base = slash + 1;
		mkdir( dir, 0700 );
	}
	int ino = inotify_init1( IN_CLOEXEC | IN_NONBLOCK );
	if ( ino < 0 || inotify_add_watch( ino, slash ? dir : ".", IN_CLOSE_WRITE | IN_MOVED_TO | ( wayland ? IN_DELETE : 0 ) ) < 0 )
	{
		say( "can't watch for pictures (%s)", strerror( errno ) );
		return 1;
	}
	uint8_t *last = NULL;
	time_t taken_at = 0;
	int fails = 0, off = 0, stale = 0, shown = 0;
	long long slept_ms = slept();
	char offname[ 4200 ];
	snprintf( offname, sizeof( offname ), "%s.off", base );
	if ( wayland )
	{
		/* a "screens off" from before doesn't count: the person is here now, starting this */
		char was[ 4200 ];
		snprintf( was, sizeof( was ), "%s.off", frame );
		unlink( was );
		mark_leased( frame, want );
	}
	for ( int first = 1;; first = 0 )
	{
		if ( !first )
		{
			struct pollfd pf[ 2 ] = { { .fd = ino, .events = POLLIN }, { .fd = wfd, .events = POLLIN } };
			/* no timeout: nothing at all happens until a new picture comes (no CPU at rest); from the desktop: one look a
			 * minute after the last picture, to go black */
			int got = poll( pf, wfd >= 0 ? 2 : 1, wayland && shown && !stale && !off ? 60000 : -1 );
			if ( got < 0 && errno != EINTR )
				return 1;
			if ( stop )
			{
				mark_leased( frame, NULL );
				return 0;
			}
#ifdef HEARTH_WAYLAND
			if ( wayland && got > 0 && pf[ 1 ].revents && ( wl_display_dispatch( l.dpy ) < 0 || l.finished ) )
			{
				say( "%s", l.finished ? "the desktop took the screen back" : "the desktop ended" );
				mark_leased( frame, NULL );
				return 0;
			}
#endif
			if ( wayland && got == 0 )
			{
				memset( k.b[ !k.front ].map, 0, k.b[ !k.front ].size );
				if ( commit( &k, k.b[ !k.front ].fb, 0 ) == 0 )
					k.front = !k.front;
				free( last );
				last = NULL;
				stale = 1;
				continue;
			}
			char ev[ 4096 ] __attribute__( ( aligned( __alignof__( struct inotify_event ) ) ) );
			int ours = 0;
			ssize_t n;
			while ( ( n = read( ino, ev, sizeof( ev ) ) ) > 0 )
				for ( char *p = ev; p < ev + n; )
				{
					struct inotify_event *e = (struct inotify_event *)p;
					if ( e->len && ( strcmp( e->name, base ) == 0 || ( wayland && strcmp( e->name, offname ) == 0 ) ) )
						ours = 1;
					p += sizeof( *e ) + e->len;
				}
			if ( !wayland && getppid() != parent )
				return 0; /* gamescope is gone */
			if ( !ours )
				continue;
		}
		if ( wayland )
		{
			int o = asked_off( frame );
			if ( o != off && power( &k, !o ) == 0 )
				off = o;
			if ( off )
				continue;
			/* the PC slept: the card may have forgotten the pictures' memory, so new ones */
			long long z = slept();
			if ( z - slept_ms > 500 )
			{
				struct buf old[ 2 ] = { k.b[ 0 ], k.b[ 1 ] }, fresh[ 2 ];
				if ( make_buf( k.fd, k.mode.hdisplay, k.mode.vdisplay, &fresh[ 0 ] ) == 0 &&
					make_buf( k.fd, k.mode.hdisplay, k.mode.vdisplay, &fresh[ 1 ] ) == 0 )
				{
					k.b[ 0 ] = fresh[ 0 ];
					k.b[ 1 ] = fresh[ 1 ];
					k.front = 0;
					power( &k, 1 );
					for ( int i = 0; i < 2; i++ )
					{
						drmModeRmFB( k.fd, old[ i ].fb );
						munmap( old[ i ].map, old[ i ].size );
						struct drm_mode_destroy_dumb d = { .handle = old[ i ].handle };
						drmIoctl( k.fd, DRM_IOCTL_MODE_DESTROY_DUMB, &d );
					}
				}
				free( last );
				last = NULL;
				slept_ms = z;
			}
			/* the screen's engine is off, though nobody asked */
			if ( shown && !is_on( &k ) )
				power( &k, 1 );
		}
		uint8_t *pic = read_frame( frame );
		if ( !pic )
		{
			if ( once )
				break;
			continue;
		}
		shown = 1;
		stale = 0;
		if ( last && memcmp( last, pic, FW * FH * 4 ) == 0 )
		{
			if ( wayland && time( NULL ) - taken_at >= 5 )
			{
				taken_at = time( NULL );
				mark_taken( frame );
			}
			free( pic );
			continue;
		}
		int back = !k.front;
		fill( &k, &k.b[ back ], pic );
		r = commit( &k, k.b[ back ].fb, 0 );
		if ( r < 0 )
		{
			free( pic );
			/* the lease taken back (gamescope ending) or the screen gone: stop after a few tries */
			say( "couldn't show the picture (%s)", strerror( -r ) );
			/* (from the desktop: while another desktop or a text screen is in front it's refused; the next picture tries
			 * again, and the desktop says when the lease is over) */
			if ( wayland )
				continue;
			if ( ++fails >= 3 || r == -EACCES || r == -ENOENT )
				return 0;
			continue;
		}
		fails = 0;
		k.front = back;
		free( last );
		last = pic;
		if ( time( NULL ) - taken_at >= 5 )
		{
			taken_at = time( NULL );
			mark_taken( frame );
		}
		if ( once )
			break;
	}
	if ( dumpto )
		return dump( &k, dumpto ) < 0 ? 1 : 0;
	return 0;
}
