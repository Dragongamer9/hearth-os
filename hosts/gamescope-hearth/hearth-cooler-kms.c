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

int main( int argc, char **argv )
{
	int lease_fd = -1, once = 0;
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
		else if ( !strcmp( a, "--version" ) ) { puts( "hearth-cooler-kms 1" ); return 0; }
		else { say( "usage: --lease-fd N | --card PATH, --connector NAME [--frame PATH] [--once] [--dump FILE]" ); return 2; }
	}
	char framebuf[ 4096 ];
	if ( !frame )
	{
		const char *rt = getenv( "XDG_RUNTIME_DIR" );
		snprintf( framebuf, sizeof( framebuf ), "%s/hearth/cooler-frame", rt && *rt ? rt : "/tmp" );
		frame = framebuf;
	}
	struct kms k = { .fd = -1 };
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
	int r = commit( &k, k.b[ 0 ].fb, 1 );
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
	if ( ino < 0 || inotify_add_watch( ino, slash ? dir : ".", IN_CLOSE_WRITE | IN_MOVED_TO ) < 0 )
	{
		say( "can't watch for pictures (%s)", strerror( errno ) );
		return 1;
	}
	uint8_t *last = NULL;
	time_t taken_at = 0;
	int fails = 0;
	for ( int first = 1;; first = 0 )
	{
		if ( !first )
		{
			struct pollfd pf = { .fd = ino, .events = POLLIN };
			/* no timeout: nothing at all happens until a new picture comes (no CPU at rest) */
			if ( poll( &pf, 1, -1 ) < 0 && errno != EINTR )
				return 1;
			char ev[ 4096 ] __attribute__( ( aligned( __alignof__( struct inotify_event ) ) ) );
			int ours = 0;
			ssize_t n;
			while ( ( n = read( ino, ev, sizeof( ev ) ) ) > 0 )
				for ( char *p = ev; p < ev + n; )
				{
					struct inotify_event *e = (struct inotify_event *)p;
					if ( e->len && strcmp( e->name, base ) == 0 )
						ours = 1;
					p += sizeof( *e ) + e->len;
				}
			if ( getppid() != parent )
				return 0; /* gamescope is gone */
			if ( !ours )
				continue;
		}
		uint8_t *pic = read_frame( frame );
		if ( !pic )
		{
			if ( once )
				break;
			continue;
		}
		if ( last && memcmp( last, pic, FW * FH * 4 ) == 0 )
		{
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
