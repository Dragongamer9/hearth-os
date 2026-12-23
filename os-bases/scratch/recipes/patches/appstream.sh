# Built for another system it runs the build machine's own appstreamcli once, for its own release notes, and asks for one as new as itself: any 1.x does.
sed -i "s/version: '>=' + as_version, native: true/version: '>=1.0', native: true/" data/meson.build
