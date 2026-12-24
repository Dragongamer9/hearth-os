#!/usr/bin/env python3
"""Nvidia's download, sorted into the system's folders by its own list (.manifest). Nothing is changed in any file.

    nvidia-pick.py UNPACKED LAYER VERSION
    nvidia-pick.py --cards supported-gpus.json     the cards the open kernel modules are for: "2F04 NVIDIA GeForce RTX 5070"

Left out: what Hearth builds itself (libglvnd, the OpenCL loader), the X server's parts, Nvidia's settings window and
installer, the kernel's side (built from source), data center tools, and the documentation but the license.
"""
import json
import os
import shutil
import sys

LIB = 'LIB'
# Type in the list -> where it goes (LIB: /usr/lib or /usr/lib32).
PLACE = {
    'OPENGL_LIB': LIB, 'OPENGL_SYMLINK': LIB, 'TLS_LIB': LIB, 'CUDA_LIB': LIB, 'CUDA_SYMLINK': LIB,
    'OPENCL_LIB': LIB, 'OPENCL_LIB_SYMLINK': LIB, 'UTILITY_LIB': LIB, 'UTILITY_LIB_SYMLINK': LIB,
    'NVCUVID_LIB': LIB, 'NVCUVID_LIB_SYMLINK': LIB, 'ENCODEAPI_LIB': LIB, 'ENCODEAPI_LIB_SYMLINK': LIB,
    'VDPAU_LIB': LIB + '/vdpau', 'VDPAU_SYMLINK': LIB + '/vdpau', 'GBM_BACKEND_LIB_SYMLINK': LIB + '/gbm',
    'WINE_LIB': LIB + '/nvidia/wine',
    'CUDA_ICD': 'etc/OpenCL/vendors', 'VULKAN_ICD_JSON': 'usr/share/vulkan', 'GLVND_EGL_ICD_JSON': 'usr/share/glvnd/egl_vendor.d',
    'EGL_EXTERNAL_PLATFORM_JSON': 'usr/share/egl/egl_external_platform.d', 'APPLICATION_PROFILE': 'usr/share/nvidia',
    'OPENGL_DATA': 'usr/share/nvidia', 'NVIDIA_MODPROBE': 'bin',
}
PROGRAMS = {'nvidia-smi', 'nvidia-debugdump', 'nvidia-powerd'}
# Data centers, certified car screens, OpenSSL 1.1, the settings window.
LEFT_OUT = ('libnvidia-gtk', 'libnvidia-wayland-client', 'libnvidia-imex', 'libnvidia-fmdrv', 'libnvidia-vksc', 'libnvidia-pkcs11.so',
            'libnvidia-sandboxutils', 'nvngx_update.exe')


def files(manifest):
    """(name, mode, type, 32-bit, folder, target) for every line."""
    for line in manifest.splitlines():
        w = line.split()
        if len(w) < 3 or not w[1].isdigit():
            continue
        name, mode, kind, rest = w[0], int(w[1], 8), w[2], [x for x in w[3:] if ':' not in x]
        compat = 'COMPAT32' in rest
        rest = [x for x in rest if x not in ('COMPAT32', 'NATIVE')]
        target = rest.pop() if kind.endswith('SYMLINK') and rest else None
        yield name, mode, kind, compat, rest[0] if rest else '', target


def pick(src, dst, version):
    got = {}
    for name, mode, kind, compat, folder, target in files(open(os.path.join(src, '.manifest'), encoding='utf-8').read()):
        base = os.path.basename(name)
        if base.startswith(LEFT_OUT):
            continue
        if kind == 'FIRMWARE':
            to = 'lib/firmware/nvidia/' + version
        elif kind == 'UTILITY_BINARY' and base in PROGRAMS:
            to = 'bin'
        elif kind in PLACE:
            to = PLACE[kind].replace(LIB, 'usr/lib32' if compat else 'usr/lib', 1)
        elif base == 'LICENSE' and '/' not in name:
            to = 'usr/share/licenses/nvidia'
        elif base == 'dlsnetparams.csv':
            to = 'usr/share/nvidia/nvidia-powerd'
        elif base == 'nvidia-dbus.conf':
            to = 'usr/share/dbus-1/system.d'
        else:
            continue
        if kind == 'VULKAN_ICD_JSON':
            to += '/' + folder.strip('/')
        # "libvdpau_nvidia.so / vdpau/libvdpau_nvidia.so.X": a link for compilers, one folder up
        if kind == 'VDPAU_SYMLINK' and target and '/' in target:
            continue
        os.makedirs(os.path.join(dst, to), exist_ok=True)
        out = os.path.join(dst, to, base)
        if target is not None:
            if kind == 'GBM_BACKEND_LIB_SYMLINK':
                target = '../' + target
            if not os.path.lexists(out):
                os.symlink(target, out)
        else:
            shutil.copyfile(os.path.join(src, name), out)
            os.chmod(out, mode)
        got[kind] = got.get(kind, 0) + 1
    must = ['usr/lib/libGLX_nvidia.so.0', 'usr/lib32/libGLX_nvidia.so.0', 'usr/lib/libEGL_nvidia.so.0', 'usr/lib/gbm/nvidia-drm_gbm.so', 'usr/lib/libcuda.so.1',
            'usr/share/vulkan/icd.d/nvidia_icd.json', 'usr/share/glvnd/egl_vendor.d/10_nvidia.json', 'bin/nvidia-smi', 'bin/nvidia-modprobe',
            'usr/share/licenses/nvidia/LICENSE', 'lib/firmware/nvidia/%s/gsp_ga10x.bin' % version, 'lib/firmware/nvidia/%s/gsp_tu10x.bin' % version]
    gone = [m for m in must if not os.path.exists(os.path.join(dst, m))]
    if gone:
        sys.exit("not in Nvidia's download any more: " + ', '.join(gone))
    print('Nvidia: ' + ', '.join('%s %d' % kv for kv in sorted(got.items())))


def cards(path):
    out = {}
    for c in json.load(open(path, encoding='utf-8'))['chips']:
        if not c.get('legacybranch') and 'kernelopen' in c.get('features', []):
            out.setdefault(c['devid'].upper().replace('0X', ''), c['name'])
    if len(out) < 100:
        sys.exit("Nvidia's list of cards has changed: only %d for the open modules" % len(out))
    for i in sorted(out):
        print(i, out[i])


if __name__ == '__main__':
    if sys.argv[1] == '--cards':
        cards(sys.argv[2])
    else:
        pick(*sys.argv[1:4])
