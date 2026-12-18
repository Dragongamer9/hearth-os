/* A stand-in for gamescope in CI: the DRM master of a virtual card (vkms) that leases one screen with the very code
 * Hearth's gamescope uses (hearth_lease_start, min 1 CRTC since vkms has one) and starts hearth-cooler-kms with it.
 *   lessor CARD CONNECTOR HELPER SECONDS   → stays SECONDS, then exits (the lease ends; the helper gets SIGTERM) */
#include "../hearth_lease.h"
#include <sys/wait.h>

int main( int argc, char **argv )
{
	if ( argc < 5 )
		return 2;
	int fd = open( argv[ 1 ], O_RDWR | O_CLOEXEC );
	if ( fd < 0 || drmSetMaster( fd ) < 0 )
	{
		printf( "::error title=lessor::can't be the card's master (%s)\n", strerror( errno ) );
		return 1;
	}
	drmSetClientCap( fd, DRM_CLIENT_CAP_UNIVERSAL_PLANES, 1 );
	drmSetClientCap( fd, DRM_CLIENT_CAP_ATOMIC, 1 );
	struct hearth_lease l;
	if ( !hearth_lease_start( fd, argv[ 2 ], argv[ 3 ], 1, &l ) )
	{
		printf( "::error title=lessor::nothing leased: %s\n", l.why );
		return 1;
	}
	printf( "leased %s: connector %u crtc %u plane %u lessee %u helper %d\n", l.name, l.connector, l.crtc, l.plane, l.lessee, (int)l.helper );
	fflush( stdout );
	/* gamescope's own commits never touch the leased objects; here the lessor just keeps the lease */
	sleep( (unsigned)atoi( argv[ 4 ] ) );
	return 0;
}
