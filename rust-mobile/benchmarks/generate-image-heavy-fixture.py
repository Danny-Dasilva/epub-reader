#!/usr/bin/env python3
"""Create a deterministic, synthetic image-heavy EPUB for loading tests."""
import argparse
import random
import struct
import zipfile
import zlib
from pathlib import Path


def chunk(kind: bytes, data: bytes) -> bytes:
    return (struct.pack(">I", len(data)) + kind + data
            + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff))


def generate(output: Path) -> None:
    rng = random.Random(20261108)
    width = height = 768
    rows = b"".join(b"\x00" + rng.randbytes(width * 3) for _ in range(height))
    png = (b"\x89PNG\r\n\x1a\n"
           + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b""))
    container = (b'<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0">'
                 b'<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    manifest = "".join(f'<item id="i{i}" href="image{i}.png" media-type="image/png"/>' for i in range(4))
    opf = (f'<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">'
           f'<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">image-heavy-20261108</dc:identifier>'
           f'<dc:title>Image Heavy Test</dc:title><dc:language>en</dc:language></metadata><manifest>'
           f'<item id="c" href="chapter.xhtml" media-type="application/xhtml+xml"/>{manifest}</manifest>'
           f'<spine><itemref idref="c"/></spine></package>')
    body = "".join(f'<p>Paragraph {i} begins the image section.</p><img src="image{i}.png" alt="Synthetic image {i}"/>' for i in range(4))
    chapter = (f'<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Image test</title></head>'
               f'<body><h1>The lighthouse shines brightly.</h1>{body}</body></html>')
    with zipfile.ZipFile(output, "w") as archive:
        def write(name: str, data: str | bytes, compression: int) -> None:
            info = zipfile.ZipInfo(name, (2020, 1, 1, 0, 0, 0))
            info.compress_type = compression
            archive.writestr(info, data)
        write("mimetype", "application/epub+zip", zipfile.ZIP_STORED)
        write("META-INF/container.xml", container, zipfile.ZIP_DEFLATED)
        write("OEBPS/content.opf", opf, zipfile.ZIP_DEFLATED)
        write("OEBPS/chapter.xhtml", chapter, zipfile.ZIP_DEFLATED)
        for i in range(4):
            write(f"OEBPS/image{i}.png", png, zipfile.ZIP_STORED)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.error("output already exists")
    generate(args.output)
