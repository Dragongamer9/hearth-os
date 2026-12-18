/* Which display engine (CRTC) and plane Hearth's gamescope leases with the cooler's screen (hearth_lease_pick).
 * cc -o test_pick test_pick.c $(pkg-config --cflags --libs libdrm) && ./test_pick */
#include "../hearth_lease.h"
#include <assert.h>

static int fails = 0;
#define CHECK( c, what ) do { if ( !( c ) ) { printf( "::error title=lease pick::%s\n", what ); fails++; } else printf( "ok - %s\n", what ); } while ( 0 )

int main( void )
{
	/* The owner's NVIDIA card: 4 heads, a primary plane each (only its own head), cursors likewise, overlays shared. */
	uint32_t crtcs[ 4 ] = { 100, 101, 102, 103 };
	struct hearth_lease_plane planes[] = {
		{ 10, 1u << 0, DRM_PLANE_TYPE_PRIMARY }, { 11, 1u << 0, DRM_PLANE_TYPE_CURSOR },
		{ 12, 1u << 1, DRM_PLANE_TYPE_PRIMARY }, { 13, 1u << 1, DRM_PLANE_TYPE_CURSOR },
		{ 14, 1u << 2, DRM_PLANE_TYPE_PRIMARY }, { 15, 1u << 3, DRM_PLANE_TYPE_PRIMARY },
		{ 16, 0xf, DRM_PLANE_TYPE_OVERLAY },
	};
	int n = sizeof( planes ) / sizeof( planes[ 0 ] );
	int ci = -1, pi = -1;

	/* DP-3 not on any CRTC (labwc gone): the last one it may use, with that CRTC's own primary plane */
	CHECK( hearth_lease_pick( 0xf, 0, crtcs, 4, planes, n, 2, &ci, &pi ) == HEARTH_PICK_OK && ci == 3 && planes[ pi ].id == 15,
		"free connector: the last CRTC and its own primary plane" );
	/* DP-3 still on CRTC 101 from the desktop: that one stays with it (gamescope can't turn it off under it) */
	CHECK( hearth_lease_pick( 0xf, 101, crtcs, 4, planes, n, 2, &ci, &pi ) == HEARTH_PICK_OK && ci == 1 && planes[ pi ].id == 12,
		"connector still on a CRTC: that CRTC, never another" );
	/* on a CRTC it may not use (shouldn't happen): nothing, rather than taking one from the main screen */
	CHECK( hearth_lease_pick( 0x1, 102, crtcs, 4, planes, n, 2, &ci, &pi ) == HEARTH_PICK_NO_CRTC, "its CRTC isn't one it may use: nothing leased" );
	/* only one CRTC: the main screen keeps it */
	CHECK( hearth_lease_pick( 0x1, 0, crtcs, 1, planes, n, 2, &ci, &pi ) == HEARTH_PICK_TOO_FEW_CRTCS, "one CRTC: nothing leased (the main screen needs it)" );
	/* the tests' own lessor on vkms may lease a one-CRTC card */
	CHECK( hearth_lease_pick( 0x1, 0, crtcs, 1, planes, n, 1, &ci, &pi ) == HEARTH_PICK_OK && ci == 0 && planes[ pi ].id == 10, "min 1 CRTC (tests only)" );
	/* a primary plane shared with other CRTCs: libliftoff could put the main screen on it, so nothing leased */
	struct hearth_lease_plane shared[] = { { 20, 0x3, DRM_PLANE_TYPE_PRIMARY }, { 21, 0x3, DRM_PLANE_TYPE_PRIMARY } };
	CHECK( hearth_lease_pick( 0x3, 0, crtcs, 2, shared, 2, 2, &ci, &pi ) == HEARTH_PICK_NO_PLANE, "shared primary planes: nothing leased" );
	/* no possible CRTC at all */
	CHECK( hearth_lease_pick( 0, 0, crtcs, 4, planes, n, 2, &ci, &pi ) == HEARTH_PICK_NO_CRTC, "no possible CRTC: nothing leased" );
	/* the words for gamescope's log */
	CHECK( strlen( hearth_lease_pick_words( HEARTH_PICK_NO_PLANE ) ) > 5, "each reason has words" );
	/* nothing asked: nothing leased, nothing started */
	struct hearth_lease l;
	CHECK( hearth_lease_start( -1, "", "/bin/true", 2, &l ) == 0 && l.crtc == 0 && l.helper == 0, "nothing asked: nothing leased" );
	CHECK( hearth_lease_start( -1, "DP-3", "/nonexistent/hearth-cooler-kms", 2, &l ) == 0 && l.crtc == 0 && strstr( l.why, "helper" ),
		"helper missing: nothing leased, and it says why" );
	return fails ? 1 : 0;
}
