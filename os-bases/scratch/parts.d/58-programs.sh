# Programs controls in Mantel, Settings and Files start (programs/README.md): shared folders, fingerprints, reading a picture's words, git,
# vaults, the screen reader and hearth-handy's small ones. Sourced by build.sh with $root, $sys, $out, $here (before 60-devices, which puts
# udev's rules together). Each piece's size is said.
pr="$here/programs"; pr_strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"; pr_said=""
pr_was="$(du -sk "$root" | cut -f1)"
pr_size() { local now; now="$(du -sk "$root" | cut -f1)"; pr_said+="$1 $(( (now - pr_was + 512) / 1024 )) MB · "; pr_was="$now"; }
pr_bin() { local b d f; for b in "$@"; do f=""; for d in bin sbin; do [ -e "$sys/usr/$d/$b" ] && f="$sys/usr/$d/$b" && break; done
  # (PR_MAY_MISS: only the quick run says that, for ones still being made)
  [ -z "$f" ] && [[ " ${PR_MAY_MISS:-} " == *" $b "* ]] && { echo "::warning::$b isn't built yet"; continue; }
  [ -n "$f" ] || { echo "error: $b isn't in the C groundwork (recipes/list.d/58-programs.list)"; exit 1; }
  rm -f "$root/bin/$b"; install -m755 "$(readlink -f "$f")" "$root/bin/$b"; "$pr_strip" "$root/bin/$b" 2>/dev/null || true; done; }
mkdir -p "$root"/usr/{libexec/hearth,lib/tmpfiles.d,lib/systemd/system,lib/udev/rules.d} "$root"/etc/{hearth/services,samba,elogind}
[ -d "$sys/usr/share/licenses" ] && mkdir -p "$root/usr/share/licenses" && cp -a "$sys/usr/share/licenses/." "$root/usr/share/licenses/"

# --- Hearth's own small programs, one file under many names
cargo test -q --manifest-path "$pr/handy/Cargo.toml" --target-dir "$out/target-test" -- --test-threads=1
cargo build --release --manifest-path "$pr/handy/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-handy" "$root/bin/hearth-handy"
for n in ddcutil cec-ctl boltctl usbguard lsusb scanimage zbarimg heif-dec heif-convert hunspell wrestool icotool gcore mokutil dmidecode ethtool hdparm orca; do ln -sfn hearth-handy "$root/bin/$n"; done
install -m644 "$pr/data/60-hearth-programs.rules" "$root/usr/lib/udev/rules.d/"
install -m644 "$pr/data/usb-printers.service" "$root/etc/hearth/services/"
pr_size "small ones"
# The English dictionary (SCOWL's, as Settings' other languages come from the same place).
svc_get https://registry.npmjs.org/dictionary-en/-/dictionary-en-4.0.0.tgz 160cba5e6c0230d43d70b0c929e498566ff2c3c4bcf840318d98ce28e31ee756 dictionary-en-4.0.0.tgz
mkdir -p "$root/usr/share/hunspell" "$root/usr/share/licenses/dictionary-en"
for f in aff dic; do tar -xzOf "$out/downloads/dictionary-en-4.0.0.tgz" "package/index.$f" > "$root/usr/share/hunspell/en_US.$f"; done
tar -xzOf "$out/downloads/dictionary-en-4.0.0.tgz" package/license > "$root/usr/share/licenses/dictionary-en/license"
pr_size "spelling"
# Talking into words (Super and H): the command alone; its voice is got in Settings.
pr_bin whisper-cli; pr_size "talking into words"

# --- shared folders: Samba (this PC's), GVfs with wsdd and MTP (other PCs', Windows ones by themselves, and phones on a cable)
pr_bin smbd smbpasswd pdbedit testparm smbstatus smbclient
rm -rf "$root/usr/lib/samba"; cp -a "$sys/usr/lib/samba" "$root/usr/lib/"; mkdir -p "$root/usr/libexec/samba"
# (what lists the shares; not the printers', the search's and the cluster's)
for b in samba-dcerpcd rpcd_classic rpcd_epmapper rpcd_winreg; do install -m755 "$sys/usr/libexec/samba/$b" "$root/usr/libexec/samba/$b"; done
if [ -d "$root/usr/lib/samba/vfs" ]; then for f in "$root"/usr/lib/samba/vfs/*.so; do case "$(basename "$f" .so)" in recycle|full_audit|acl_xattr|streams_xattr|fruit|catia|btrfs|dirsort) ;; *) rm -f "$f" ;; esac; done; fi
find "$root/usr/lib/samba" "$root/usr/libexec/samba" -type f -exec "$pr_strip" --strip-unneeded {} + 2>/dev/null || true
[ -f "$root/etc/samba/smb.conf" ] || printf '# Samba, for Hearth'"'"'s shared folders: they are in files of their own, added at the end when one is shared.\n[global]\n   workgroup = WORKGROUP\n' > "$root/etc/samba/smb.conf"
install -m644 "$pr/data/smbd.service" "$pr/data/hearth-share-name.service" "$root/usr/lib/systemd/system/"
printf 'd /var/lib/samba 0755 root root -\nd /var/lib/samba/private 0700 root root -\nd /var/cache/samba 0755 root root -\nd /var/log/samba 0750 root root -\nd /run/samba 0755 root root -\n' > "$root/usr/lib/tmpfiles.d/hearth-samba.conf"
# Letters as older Windows programs and files have them (glibc's converters for Europe's; Samba wants CP850).
if [ -d "$sys/usr/lib/gconv" ]; then mkdir -p "$root/usr/lib/gconv"; cp -a "$sys"/usr/lib/gconv/gconv-modules* "$root/usr/lib/gconv/"
  for x in ISO8859 CP125 IBM437 IBM850 IBM852 IBM866 KOI8 UTF-16 UTF-32 UTF-7; do cp -a "$sys/usr/lib/gconv/$x"*.so "$root/usr/lib/gconv/" 2>/dev/null || true; done; rm -f "$root/usr/lib/gconv/gconv-modules.cache"; "$pr_strip" "$root"/usr/lib/gconv/*.so
else echo "error: glibc's converters aren't in the sysroot"; exit 1; fi
pr_size "sharing (Samba)"
mkdir -p "$root/usr/lib/gio" "$root/usr/share/gvfs"
cp -a "$sys/usr/share/gvfs/." "$root/usr/share/gvfs/"; cp -a "$sys/usr/lib/gvfs" "$root/usr/lib/"
for f in "$sys"/usr/libexec/gvfs*; do install -m755 "$f" "$root/usr/libexec/"; done
find "$root/usr/lib/gvfs" -name '*.a' -delete; "$pr_strip" --strip-unneeded "$root"/usr/libexec/gvfs* "$root"/usr/lib/gvfs/*.so 2>/dev/null || true
cp "$sys"/usr/share/dbus-1/services/org.gtk.vfs.* "$root/usr/share/dbus-1/services/"
[ -f "$root/usr/lib/gio/modules/libgvfsdbus.so" ] || { echo "error: GVfs's part for programs isn't in (50-apps copies the modules)"; exit 1; }
install -m755 "$sys/usr/bin/wsdd" "$root/usr/libexec/hearth/wsdd.py"; install -m755 "$pr/data/wsdd" "$root/bin/wsdd"
# Closing a vault, an AppImage or a shared folder (fusermount3) reads what's open here.
[ -e "$root/etc/mtab" ] || ln -s ../proc/self/mounts "$root/etc/mtab"
pr_size "other PCs' folders, phones (GVfs)"

# --- fingerprints: fprintd, started by the message bus when asked. Never the only way in (docs/FINGERPRINT.md): off for everybody until
# turned on, beside the password, never in front of it.
install -m755 "$sys/usr/libexec/fprintd" "$root/usr/libexec/fprintd"; "$pr_strip" "$root/usr/libexec/fprintd"
pr_bin fprintd-enroll fprintd-list fprintd-delete fprintd-verify
# (where its own words for the message bus and polkit went has the groundwork's folder in it: looked for, not guessed, as in 65-sensors)
mkdir -p "$root"/usr/share/dbus-1/{system.d,system-services} "$root/usr/share/polkit-1/actions"
for f in net.reactivated.Fprint.conf:usr/share/dbus-1/system.d net.reactivated.Fprint.service:usr/share/dbus-1/system-services net.reactivated.fprint.device.policy:usr/share/polkit-1/actions; do
  at="$(find "$sys" -name "${f%%:*}" -type f -print -quit)"; [ -n "$at" ] || { echo "error: fprintd's ${f%%:*} isn't in the C groundwork: $(find "$sys" -iname '*reactivated*' | head | tr '\n' ' ')"; exit 1; }
  install -m644 "$at" "$root/${f#*:}/${f%%:*}"; done
at="$(find "$sys" -name fprintd.conf -type f -print -quit)"; [ -n "$at" ] && install -m644 "$at" "$root/etc/fprintd.conf"
pam="$(find "$sys" -name pam_fprintd.so -type f -print -quit)"; [ -n "$pam" ] && install -Dm755 "$pam" "$root/usr/lib/security/pam_fprintd.so" && "$pr_strip" "$root/usr/lib/security/pam_fprintd.so"
[ -f "$root/usr/lib/security/pam_fprintd.so" ] && [ -f "$root/usr/share/dbus-1/system-services/net.reactivated.Fprint.service" ] || { echo "error: fprintd's PAM module or its bus file isn't in (30-session copies them)"; exit 1; }
install -m644 "$pr/data/hearth-fingerprint" "$root/etc/pam.d/hearth-fingerprint"
install -m644 "$here/../peppermint/system_files/etc/pam.d/hearth-fingerprint-polkit" "$root/etc/pam.d/hearth-fingerprint-polkit"
pr_fp() { HEARTH_PAMD="$root/etc/pam.d" HEARTH_FP_LISTS="$root/etc/nimbus/fingerprint" python3 "$here/../../os/system_files/usr/libexec/nimbus/hearth-fingerprint-pam" "$1"; }
pr_fp install && pr_fp check || { echo "error: fingerprint sign-in didn't check out"; exit 1; }
rm -f "$root"/etc/pam.d/kde-fingerprint* "$root"/etc/pam.d/*.hearth-orig
! grep -ls pam_fprintd "$root"/etc/pam.d/{system-auth,system-login,greetd,login,sudo,su} || { echo "error: a finger would be asked for before a password"; exit 1; }
pr_size "fingerprints"

# --- the words in a picture (English; Tesseract's small, fast data), PDFs' words and first page, git, vaults
pr_bin tesseract pdftotext pdftoppm git gocryptfs eject vainfo wayland-info glxinfo eglinfo parted
[ "$(readlink -f "$sys/usr/bin/pdftotext")" ] && mkdir -p "$root/usr/share/tessdata"
[ -d "$sys/usr/share/tessdata/configs" ] && cp -a "$sys/usr/share/tessdata/configs" "$sys/usr/share/tessdata/tessconfigs" "$root/usr/share/tessdata/"
# (made with CMake it looks for its data in the folder it's started from)
mkdir -p "$root/usr/libexec/hearth"; if [ -e "$root/bin/tesseract" ]; then mv "$root/bin/tesseract" "$root/usr/libexec/hearth/tesseract"
  printf '#!/bin/sh\n# Reads the words in a picture, with its data from /usr/share/tessdata.\nexport TESSDATA_PREFIX="${TESSDATA_PREFIX:-/usr/share/tessdata}"\nexec /usr/libexec/hearth/tesseract "$@"\n' > "$root/bin/tesseract"; chmod 755 "$root/bin/tesseract"; fi
svc_get https://github.com/tesseract-ocr/tessdata_fast/raw/4.1.0/eng.traineddata 7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2 eng.traineddata
cp "$out/downloads/eng.traineddata" "$root/usr/share/tessdata/"
pr_size "reading pictures"
mkdir -p "$root/usr/libexec/git-core" "$root/usr/share/git-core"; cp -a "$sys/usr/libexec/git-core/." "$root/usr/libexec/git-core/"; cp -a "$sys/usr/share/git-core/templates" "$root/usr/share/git-core/"
# (its commands are all the one program: links to it, wherever they led)
find "$root/usr/libexec/git-core" -type l -lname '*git' -exec ln -sfn /usr/bin/git {} \;; [ -L "$root/usr/libexec/git-core/git" ] || ln -sfn /usr/bin/git "$root/usr/libexec/git-core/git"
for x in upload-pack receive-pack upload-archive; do ln -sfn git "$root/bin/git-$x"; done
find "$root/usr/libexec/git-core" -type f -exec "$pr_strip" {} + 2>/dev/null || true
pr_size "git"
# glibc's own "which libraries does it need"
sed 's#^RTLDLIST=.*#RTLDLIST="/lib64/ld-linux-x86-64.so.2 /lib/ld-linux.so.2"#' "$sys/usr/bin/ldd" > "$root/bin/ldd"; chmod 755 "$root/bin/ldd"

# --- the screen reader's voice, in the languages Settings has
pr_bin espeak-ng; cp -a "$sys/usr/share/espeak-ng-data" "$root/usr/share/"
for f in "$root"/usr/share/espeak-ng-data/*_dict; do case "$(basename "$f" _dict)" in en|es|fr|de|it|pt|nl|pl|sv|da|nb|no|fi|cs|hu|ro|el|tr|ru|uk|ar|he|hi|th|vi|id|ja|ko|cmn) ;; *) rm -f "$f" ;; esac; done
pr_size "the voice"

# --- hibernating: not offered, and why (programs/README.md)
install -m644 "$pr/data/sleep.conf" "$root/etc/elogind/sleep.conf"; install -m644 "$pr/data/no-hibernate" "$root/usr/share/nimbus/no-hibernate"
# What this part's libraries need and what isn't needed any more is said here, not found out by somebody.
pr_miss=""; for f in "$root"/usr/libexec/hearth/tesseract "$root"/bin/{smbd,git,pdftotext,fprintd-list,vainfo,wayland-info,espeak-ng} "$root"/usr/libexec/{fprintd,gvfsd,gvfsd-smb,gvfsd-mtp}; do
  [ -e "$f" ] || continue; for l in $(readelf -d "$f" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do [ -e "$root/usr/lib/$l" ] || [ -e "$root/usr/lib/samba/$l" ] || [ -e "$root/usr/lib/gvfs/$l" ] || pr_miss+=" $l ($(basename "$f"))"; done; done
[ -z "$pr_miss" ] || { echo "error: libraries that aren't there:$pr_miss"; exit 1; }
mkdir -p "$root/usr/share/hearth/checks" && cp "$pr"/test/*.py "$root/usr/share/hearth/checks/" 2>/dev/null || true
echo "::notice title=Programs::${pr_said% · }"
