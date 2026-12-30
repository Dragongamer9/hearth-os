"""The two screens of the virtual PC (screens-vm.yml): the owner's TV (its own mode 3840 x 2160 at 60 Hz, and 2560 x 1440 at
120 Hz) and his cooler's LCD, whose EDID is the real one from his log of Dec 16, 2026.   edid.py tv|cooler FILE"""
import sys

COOLER = bytes.fromhex(
    '00ffffffffffff000e4deb000100000015240104800705780a0dc9a057479827'
    '12484c00000001010101010101010101010101010101810c808621e026109678'
    '460446340000001e000000000000000000000000000000000000000000fd0016'
    '480f5a1e000a202020202020000000fc004e617574696c7573204c43440a0036')


def dtd(khz10, w, hb, h, vb):
    return bytes([khz10 & 255, khz10 >> 8, w & 255, hb & 255, (w >> 8) << 4 | hb >> 8, h & 255, vb & 255, (h >> 8) << 4 | vb >> 8,
                  48, 32, 3 << 4 | 5, 0, 0, 0, 0, 0, 0, 0x1a])


def tv():
    e = bytearray(COOLER[:54]) + dtd(59400, 3840, 560, 2160, 90) + dtd(49775, 2560, 160, 1440, 85) \
        + b'\0\0\0\xfc\0Beyond TV\n   ' + b'\0\0\0\x10' + bytes(14) + b'\0\0'
    e[8:10] = b'\x50\x6c'
    e[21], e[22] = 121, 68
    e[35:38] = b'\0\0\0'
    e[127] = -sum(e[:127]) & 255
    return bytes(e)


def cooler():
    e = bytearray(COOLER)
    e[127] = -sum(e[:127]) & 255
    return bytes(e)


if __name__ == '__main__':
    open(sys.argv[2], 'wb').write({'tv': tv, 'cooler': cooler}[sys.argv[1]]())
