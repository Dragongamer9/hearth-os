# The build machine's folders aren't written into what's made: file names in the asserts, and where VA-API's drivers are.
sed -i "0,/^gst_version = meson.project_version()/s##add_project_arguments('-ffile-prefix-map=$out=/usr/src', language: ['c', 'cpp'])\n&#" meson.build
sed -i "s#^driverdir = libva_dep.get_variable('driverdir'.*#driverdir = '/usr/lib/dri'#" sys/va/meson.build
grep -q "^add_project_arguments('-ffile-prefix-map" meson.build && grep -q "^driverdir = '/usr/lib/dri'" sys/va/meson.build || { echo "error: gst-plugins-bad changed: look at recipes/patches/gst-plugins-bad.sh"; exit 1; }
