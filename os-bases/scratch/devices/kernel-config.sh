#!/usr/bin/env bash
# Sets the kernel's switches from kernel.config, in the kernel's source folder (build.sh; the config check on GitHub).
#   kernel-config.sh KERNEL_CONFIG [REPORT]     (run in the unpacked kernel source)
# A switch that isn't in this kernel, or doesn't stay on because something it needs is off, is said, never silently lost.
set -euo pipefail
conf="$1"; report="${2:-/dev/stdout}"
make -s x86_64_defconfig
make -s kvm_guest.config
wanted() { awk -v how="$1" '$1==how{for(i=2;i<=NF;i++) print $i}' "$conf"; }
# -k: some switches have small letters in them (MT76x2E)
set_() { scripts/config -k "$@"; }
state() { scripts/config -k --state "$1"; }
wanted enable | sed 's/^/--enable /' | xargs scripts/config -k
wanted module | sed 's/^/--module /' | xargs scripts/config -k
wanted disable | sed 's/^/--disable /' | xargs scripts/config -k
awk '$1=="value"{print "--set-val", $2, $3} $1=="text"{print "--set-str", $2, $3}' "$conf" | xargs scripts/config -k
make -s olddefconfig 2>/dev/null
# Some are on/off only (can't be a module), and some only appear once others are on: ask again for those that aren't there yet.
for _ in 1 2 3; do
  again=()
  for s in $(wanted enable); do [ "$(state "$s")" = y ] || again+=(--enable "$s"); done
  for s in $(wanted module); do case "$(state "$s")" in m|y) ;; *) again+=(--module "$s") ;; esac; done
  [ ${#again[@]} -eq 0 ] && break
  set_ "${again[@]}"; make -s olddefconfig 2>/dev/null
done
again=(); for s in $(wanted module); do case "$(state "$s")" in m|y) ;; *) again+=(--enable "$s") ;; esac; done
[ ${#again[@]} -eq 0 ] || { set_ "${again[@]}"; make -s olddefconfig 2>/dev/null; }
all="$(mktemp)"
find . -name 'Kconfig*' -print0 | xargs -0 grep -hE '^[[:space:]]*(menu)?config[[:space:]]+[A-Za-z0-9_]+' | awk '{print $2}' | sort -u > "$all"
gone=(); off=(); part=()
for s in $(wanted enable) $(wanted module); do
  got="$(state "$s")"
  case "$got" in
    y) ;;
    m) wanted enable | grep -qx "$s" && part+=("$s") ;;
    *) if grep -qx "$s" "$all"; then off+=("$s"); else gone+=("$s"); fi ;;
  esac
done
for s in $(wanted disable); do [ "$(state "$s")" != y ] || off+=("$s(still-on)"); done
rm -f "$all"
{
  echo "not in this kernel: ${gone[*]:-none}"
  echo "didn't stay on: ${off[*]:-none}"
  echo "a module, not built in: ${part[*]:-none}"
  echo "$(grep -c '=y' .config) built in, $(grep -c '=m' .config) as modules"
} > "$report"
# What a start, Steam and the desktop can't be without: these stop the build.
bad=()
for s in EFI_STUB SQUASHFS SQUASHFS_XZ SQUASHFS_ZSTD OVERLAY_FS EXT4_FS VFAT_FS BLK_DEV_NVME SATA_AHCI BLK_DEV_SD USB_STORAGE USB_XHCI_HCD VMD BLK_DEV_LOOP EFIVAR_FS EXT4_FS_POSIX_ACL MICROCODE DRM_SIMPLEDRM USB_HID INPUT_EVDEV USER_NS SECCOMP_FILTER CGROUP_BPF FUSE_FS IA32_EMULATION MODULE_SIG MODULE_DECOMPRESS SQUASHFS_FILE_DIRECT PINCTRL_ALDERLAKE I2C_HID_ACPI; do
  [ "$(state $s)" = y ] || bad+=("$s")
done
for s in DRM_AMDGPU DRM_I915 DRM_XE DRM_NOUVEAU SND_HDA_INTEL SND_SOC_SOF_ALDERLAKE SND_SOC_INTEL_SKL_HDA_DSP_GENERIC_MACH IWLWIFI MT7921E RTW89_8851BE RTW89_8852BE BT_HCIBTUSB R8169 HID_ASUS ASUS_NB_WMI ASUS_ARMOURY BMI323_I2C JOYSTICK_XPAD HID_PLAYSTATION HID_NINTENDO HID_STEAM HID_LOGITECH_DJ HID_LOGITECH_HIDPP HID_MULTITOUCH USB_VIDEO_CLASS SERIAL_MULTI_INSTANTIATE NVIDIA_WMI_EC_BACKLIGHT SND_HDA_SCODEC_CS35L41_I2C SND_HDA_SCODEC_TAS2781_I2C SND_SOC_SOF_GEMINILAKE SND_SOC_INTEL_SOF_DA7219_MACH SND_SOC_INTEL_SOF_RT5682_MACH SND_SOC_DA7219 SND_SOC_RT5682_I2C SND_SOC_MAX98357A TOUCHSCREEN_ELAN MOUSE_ELAN_I2C CROS_EC_LPC CROS_KBD_LED_BACKLIGHT CHROMEOS_TBMC ZRAM NF_TABLES WIREGUARD TUN MAC80211_HWSIM BT_HCIVHCI; do
  case "$(state $s)" in y|m) ;; *) bad+=("$s") ;; esac
done
[ ${#bad[@]} -eq 0 ] || { echo "error: the kernel would miss what Hearth can't be without: ${bad[*]}"; exit 1; }
