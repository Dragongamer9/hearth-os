/* Hearth's gamescope: the cooler's screen leased out (hosts/gamescope-hearth/README.md).
 *
 * Steam's Game Mode (gamescope) drives one screen and turns every other screen of the graphics card off, the cooler's
 * little screen too (the owner's Corsair Nautilus II, DP-3, 640 x 480). Hearth's gamescope is Debian's own gamescope
 * with this one addition: when the session asks for it (HEARTH_GAMESCOPE_LEASE=<connector>, only with a cooler's screen
 * connected and "Show the cooler screen in Game Mode" on), gamescope leases that one screen out (a DRM lease: the
 * connector, a display engine (CRTC) and its own picture plane) before it sets up the main screen, leaves those out of
 * everything it does, and starts HEARTH_GAMESCOPE_LEASE_CMD with the lease. That helper (hearth-cooler-kms) shows the
 * pictures Hearth Cooler Screen writes. It takes no input and no focus, and it ends with gamescope (the lease ends when
 * gamescope does, and it gets SIGTERM).
 *
 * Anything that doesn't fit (no such screen, not connected, only one CRTC, a plane shared with other CRTCs, the lease
 * refused, the helper missing) leaves gamescope exactly as Debian's: nothing is leased and nothing is left out. Only
 * libdrm and libc; included by the patched DRMBackend.cpp and by the tests (hearth_lease_pick is pure).
 */
#ifndef HEARTH_LEASE_H
#define HEARTH_LEASE_H

#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <xf86drm.h>
#include <xf86drmMode.h>

#ifndef DRM_PLANE_TYPE_PRIMARY
#define DRM_PLANE_TYPE_OVERLAY 0
#define DRM_PLANE_TYPE_PRIMARY 1
#define DRM_PLANE_TYPE_CURSOR 2
#endif

#define HEARTH_LEASE_MAX 64

struct hearth_lease_plane
{
	uint32_t id;
	uint32_t possible; /* possible_crtcs: bit i = the i-th CRTC */
	int type;          /* DRM_PLANE_TYPE_* */
};

/* What was leased (all 0: nothing; gamescope then runs as Debian's). */
struct hearth_lease
{
	uint32_t connector;
	uint32_t crtc;
	int crtc_index;
	uint32_t plane;
	uint32_t lessee;
	pid_t helper;
	char name[32];
	char why[160]; /* why nothing was leased, for gamescope's log */
};

enum
{
	HEARTH_PICK_OK = 0,
	HEARTH_PICK_TOO_FEW_CRTCS = -1,
	HEARTH_PICK_NO_CRTC = -2,
	HEARTH_PICK_NO_PLANE = -3,
};

/* Which CRTC and plane go with the cooler's connector.
 *   possible     the connector's possible CRTCs (bit i = crtc_ids[i])
 *   current_crtc the CRTC driving it now (0: none): kept, so gamescope never has to turn off a CRTC that still has
 *                the cooler's connector on it (its first commit would then be refused and Game Mode wouldn't start)
 *   min_crtcs    how many CRTCs the card must have (gamescope: 2, so the main screen always keeps one)
 * The plane must be a primary plane that only this CRTC can use, so gamescope (libliftoff) can never pick it for the
 * main screen. Returns HEARTH_PICK_OK with *crtc_index and *plane_index, or why not. */
static inline int hearth_lease_pick( uint32_t possible, uint32_t current_crtc, const uint32_t *crtc_ids, int ncrtcs,
	const struct hearth_lease_plane *planes, int nplanes, int min_crtcs, int *crtc_index, int *plane_index )
{
	if ( ncrtcs < min_crtcs || ncrtcs < 1 )
		return HEARTH_PICK_TOO_FEW_CRTCS;
	int ci = -1;
	if ( current_crtc )
		for ( int i = 0; i < ncrtcs && i < 32; i++ )
			if ( crtc_ids[ i ] == current_crtc && ( possible & ( 1u << i ) ) )
				ci = i;
	if ( ci < 0 && current_crtc )
	{
		/* its CRTC isn't one it may use: never take another one away from under it */
		return HEARTH_PICK_NO_CRTC;
	}
	if ( ci < 0 )
		for ( int i = ( ncrtcs < 32 ? ncrtcs : 32 ) - 1; i >= 0; i-- )
			if ( possible & ( 1u << i ) )
			{
				ci = i;
				break;
			}
	if ( ci < 0 )
		return HEARTH_PICK_NO_CRTC;
	for ( int p = 0; p < nplanes; p++ )
		if ( planes[ p ].type == DRM_PLANE_TYPE_PRIMARY && planes[ p ].possible == ( 1u << ci ) )
		{
			*crtc_index = ci;
			*plane_index = p;
			return HEARTH_PICK_OK;
		}
	return HEARTH_PICK_NO_PLANE;
}

static inline const char *hearth_lease_pick_words( int r )
{
	switch ( r )
	{
		case HEARTH_PICK_TOO_FEW_CRTCS: return "the graphics card has only one display engine (the main screen needs it)";
		case HEARTH_PICK_NO_CRTC: return "no display engine is free for it";
		case HEARTH_PICK_NO_PLANE: return "no picture plane of its own";
		default: return "";
	}
}

/* "DP-3" for a connector, the way the kernel and gamescope name it. */
static inline void hearth_lease_name( const drmModeConnector *c, char *out, size_t n )
{
	const char *t = drmModeGetConnectorTypeName( c->connector_type );
	snprintf( out, n, "%s-%u", t ? t : "Unknown", c->connector_type_id );
}

static inline int hearth_lease_plane_type( int fd, uint32_t plane )
{
	int type = -1;
	drmModeObjectProperties *props = drmModeObjectGetProperties( fd, plane, DRM_MODE_OBJECT_PLANE );
	if ( !props )
		return -1;
	for ( uint32_t i = 0; i < props->count_props; i++ )
	{
		drmModePropertyRes *p = drmModeGetProperty( fd, props->props[ i ] );
		if ( !p )
			continue;
		if ( strcmp( p->name, "type" ) == 0 )
			type = (int)props->prop_values[ i ];
		drmModeFreeProperty( p );
	}
	drmModeFreeObjectProperties( props );
	return type;
}

/* The helper, given the lease as fd 3: `cmd --lease-fd 3 --connector DP-3`. It dies with this thread's process
 * (PR_SET_PDEATHSIG) and gamescope's exit (it SIGTERMs its children). Only async-signal-safe calls after fork. */
static inline pid_t hearth_lease_spawn( const char *cmd, int lease_fd, const char *name )
{
	char *argv[] = { (char *)cmd, (char *)"--lease-fd", (char *)"3", (char *)"--connector", (char *)name, NULL };
	pid_t parent = getpid();
	pid_t pid = fork();
	if ( pid != 0 )
		return pid;
	prctl( PR_SET_PDEATHSIG, SIGTERM, 0, 0, 0 );
	if ( getppid() != parent )
		_exit( 0 );
	/* default signal handling and nothing blocked, so gamescope's SIGTERM at its exit always ends it */
	sigset_t none;
	sigemptyset( &none );
	sigprocmask( SIG_SETMASK, &none, NULL );
	signal( SIGTERM, SIG_DFL );
	signal( SIGINT, SIG_DFL );
	signal( SIGHUP, SIG_DFL );
	if ( lease_fd == 3 )
		fcntl( 3, F_SETFD, 0 );
	else if ( dup2( lease_fd, 3 ) < 0 )
		_exit( 126 );
#ifdef SYS_close_range
	syscall( SYS_close_range, 4u, ~0u, 0u );
#endif
	execv( cmd, argv );
	_exit( 127 );
}

/* Leases `want` (a connector's name) from the DRM master `fd` and starts `cmd` with it. Fills *out (all zero when
 * nothing was leased, with out->why saying why). Returns 1 when leased. */
static inline int hearth_lease_start( int fd, const char *want, const char *cmd, int min_crtcs, struct hearth_lease *out )
{
	memset( out, 0, sizeof( *out ) );
	if ( !want || !*want )
		return 0;
	if ( !cmd || !*cmd || access( cmd, X_OK ) != 0 )
	{
		snprintf( out->why, sizeof( out->why ), "its helper isn't there (%s)", cmd ? cmd : "none given" );
		return 0;
	}
	drmModeRes *res = drmModeGetResources( fd );
	if ( !res )
	{
		snprintf( out->why, sizeof( out->why ), "the graphics card's screens can't be read" );
		return 0;
	}
	drmModeConnector *conn = NULL;
	char seen[ 96 ] = "";
	for ( int i = 0; i < res->count_connectors && !conn; i++ )
	{
		drmModeConnector *c = drmModeGetConnector( fd, res->connectors[ i ] );
		if ( !c )
			continue;
		char n[ 32 ];
		hearth_lease_name( c, n, sizeof( n ) );
		if ( strcmp( n, want ) == 0 )
			conn = c;
		else
		{
			size_t l = strlen( seen );
			if ( l + strlen( n ) + 3 < sizeof( seen ) )
				snprintf( seen + l, sizeof( seen ) - l, "%s%s", l ? ", " : "", n );
			drmModeFreeConnector( c );
		}
	}
	if ( !conn )
	{
		snprintf( out->why, sizeof( out->why ), "%s isn't on this graphics card (it has %.90s)", want, seen[ 0 ] ? seen : "none" );
		drmModeFreeResources( res );
		return 0;
	}
	if ( conn->connection != DRM_MODE_CONNECTED )
	{
		snprintf( out->why, sizeof( out->why ), "%s isn't connected", want );
		drmModeFreeConnector( conn );
		drmModeFreeResources( res );
		return 0;
	}
	uint32_t possible = drmModeConnectorGetPossibleCrtcs( fd, conn );
	uint32_t current = 0;
	if ( conn->encoder_id )
	{
		drmModeEncoder *e = drmModeGetEncoder( fd, conn->encoder_id );
		if ( e )
		{
			current = e->crtc_id;
			drmModeFreeEncoder( e );
		}
	}
	uint32_t crtcs[ HEARTH_LEASE_MAX ];
	int ncrtcs = res->count_crtcs < HEARTH_LEASE_MAX ? res->count_crtcs : HEARTH_LEASE_MAX;
	for ( int i = 0; i < ncrtcs; i++ )
		crtcs[ i ] = res->crtcs[ i ];
	struct hearth_lease_plane planes[ HEARTH_LEASE_MAX ];
	int nplanes = 0;
	drmModePlaneRes *pr = drmModeGetPlaneResources( fd );
	if ( pr )
	{
		for ( uint32_t i = 0; i < pr->count_planes && nplanes < HEARTH_LEASE_MAX; i++ )
		{
			drmModePlane *p = drmModeGetPlane( fd, pr->planes[ i ] );
			if ( !p )
				continue;
			planes[ nplanes ].id = p->plane_id;
			planes[ nplanes ].possible = p->possible_crtcs;
			planes[ nplanes ].type = hearth_lease_plane_type( fd, p->plane_id );
			nplanes++;
			drmModeFreePlane( p );
		}
		drmModeFreePlaneResources( pr );
	}
	int ci = -1, pi = -1;
	int r = hearth_lease_pick( possible, current, crtcs, ncrtcs, planes, nplanes, min_crtcs, &ci, &pi );
	if ( r != HEARTH_PICK_OK )
	{
		snprintf( out->why, sizeof( out->why ), "%s: %s", want, hearth_lease_pick_words( r ) );
		drmModeFreeConnector( conn );
		drmModeFreeResources( res );
		return 0;
	}
	uint32_t objects[ 3 ] = { conn->connector_id, crtcs[ ci ], planes[ pi ].id };
	uint32_t lessee = 0;
	int lfd = drmModeCreateLease( fd, objects, 3, O_CLOEXEC, &lessee );
	if ( lfd < 0 )
	{
		snprintf( out->why, sizeof( out->why ), "%s: the graphics card didn't lease it (%s)", want, strerror( errno ) );
		drmModeFreeConnector( conn );
		drmModeFreeResources( res );
		return 0;
	}
	out->connector = conn->connector_id;
	out->crtc = crtcs[ ci ];
	out->crtc_index = ci;
	out->plane = planes[ pi ].id;
	out->lessee = lessee;
	snprintf( out->name, sizeof( out->name ), "%s", want );
	out->helper = hearth_lease_spawn( cmd, lfd, out->name );
	if ( out->helper < 0 )
		snprintf( out->why, sizeof( out->why ), "the helper couldn't start (%s)", strerror( errno ) );
	close( lfd );
	drmModeFreeConnector( conn );
	drmModeFreeResources( res );
	return 1;
}

#endif
