# Boot checks (Hearth Store part `hearth-boot-checks`)

The fixed `hearth-etc-guard` systemd generator (os-bases/peppermint/.../system-generators/hearth-etc-guard, version 2:
it only judges programs under /usr, /bin, /sbin and /lib, and comments the drop-ins it leaves out) for PCs whose image
still has the 1.18.0 one, which hid Jellyfin's drop-in at every start. The owner chose to ship it through the Store
(Dec 12, 2026) instead of a Hearth OS release.

- `hearth-boot-checks-guard`: the POSIX sh wrapper that goes in `/etc/systemd/system-generators/hearth-etc-guard`
  (shadowing the image's one of the same name). It runs `/etc/hearth/boot-checks/hearth-etc-guard` with a hard time
  limit and execs the image's own generator on any problem (file missing or not the checked one, a tool missing, an
  error, a hang, results not copied). No python, nothing under /var. Once the image's own generator has a
  `hearth-etc-guard-version:` line as high as ours it hands over straight away.
- `hearth-boot-checks-setup.py`: `check` (dry runs: a made-up system with a known answer, the fallback for a changed,
  failing and hanging copy, and this PC's own /etc as it is now and as a start without your packages sees it, through
  /run/hearth/usr-image), `install` (the checks again, then the two files; refuses and takes an older copy off when a
  check fails; takes itself off and says so once the image has the fix), `undo`.
- `.github/scripts/hearth-boot-checks-deb.sh`: the package Store › Boot checks installs once with `hearth-admin
  deb-install` (the same route as Session › Set up sign-in). hearth-unlock puts it back after every update; its
  postinst runs `install` again, which is when it removes itself on a fixed image. Its scripts never fail (a failed
  postinst leaves dpkg half done, and hearth-unlock then starts without your packages).
- Store: `hosts/hearth-ui/apps/store/src/boot_checks.rs` and the Boot checks card on the part's page (Turn on the fixed
  boot check…, Update the boot check…, Put back the built-in boot check). Used from the next restart; nothing restarts.
- Tests: `hosts/linux/test/test_boot_checks.py` (run by quick-update.yml before the part is sent).
