# CUPS's filters (libcupsfilters, libppd, cups-filters), told where Hearth's CUPS is.
args="$args --with-cups-config=$sys/usr/bin/cups-config --with-cups-rundir=/run/cups --with-rcdir=no"
# shellcheck disable=SC1091
. "$here/recipes/build.d/svc-autotools.sh"
