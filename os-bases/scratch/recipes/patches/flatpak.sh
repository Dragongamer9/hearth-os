# It asks the build machine's bubblewrap for its version, which isn't the one Hearth has (0.11.0, 40-games; 0.10 or newer is needed: checked in
# the running system by checks.d/50-apps.sh). This is a build for another system, so it doesn't ask.
sed -i -E 's/^( *)can_run_host_binaries = .*/\1can_run_host_binaries = false/' meson.build
! grep -E 'can_run_host_binaries = ' meson.build | grep -qv false
