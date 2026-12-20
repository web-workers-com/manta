#!/usr/bin/env python3
"""Packs PNG files into packaging/windows/manta.ico (the icon of the Windows
installer, of the Start menu entry and of the entry under "Installed apps").

    python3 packaging/windows/make-ico.py ICON-256.png ICON-64.png ICON-32.png

The PNGs are stored as they are (Windows Vista and later read PNG entries), so
this needs nothing but Python: pass renderings of packaging/icon/AppIcon-1024.png
in the sizes wanted, at most 256 px, each square.
"""
import struct
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent / "manta.ico"


def png_size(data, name):
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        sys.exit(f"{name}: not a PNG file")
    w, h = struct.unpack(">II", data[16:24])
    if w != h or not 1 <= w <= 256:
        sys.exit(f"{name}: {w}x{h}; an icon entry is square and at most 256 px")
    return w


def main(paths):
    if not paths:
        sys.exit(__doc__)
    images = sorted(((png_size(d, p), d) for p in paths for d in [Path(p).read_bytes()]), reverse=True)
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = len(header) + 16 * len(images)
    entries, blobs = b"", b""
    for size, data in images:
        # Width and height 0 mean 256; 32 bits per pixel; one colour plane.
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        blobs += data
        offset += len(data)
    OUT.write_bytes(header + entries + blobs)
    print(f"{OUT}: {', '.join(str(s) for s, _ in images)} px, {OUT.stat().st_size} bytes")


if __name__ == "__main__":
    main(sys.argv[1:])
