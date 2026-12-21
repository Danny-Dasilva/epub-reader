#!/usr/bin/env python3
"""Create a deterministic synthetic one-chapter EPUB for alignment tests."""
from pathlib import Path
import sys
import zipfile


def entry(archive, name, value, method=zipfile.ZIP_DEFLATED):
    info = zipfile.ZipInfo(name, (2020, 1, 1, 0, 0, 0))
    info.compress_type = method
    info.external_attr = 0o644 << 16
    archive.writestr(info, value.encode("utf-8"), compress_type=method, compresslevel=6)


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: generate-phonon-three-sentence102.py NEW.epub")
    output = Path(sys.argv[1])
    # Exclusive creation protects previous fixtures and makes repeated runs explicit.
    with output.open("xb") as file, zipfile.ZipFile(file, "w") as archive:
        entry(archive, "mimetype", "application/epub+zip", zipfile.ZIP_STORED)
        entry(archive, "META-INF/container.xml", '<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="OEBPS/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
        entry(archive, "OEBPS/book.opf", '<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:narrator:three-sentence102</dc:identifier><dc:title>Synthetic Lighthouse</dc:title><dc:creator>Narrator</dc:creator><dc:language>en</dc:language><meta property="dcterms:modified">2020-01-01T00:00:00Z</meta></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="chapter" href="chapter.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="chapter"/></spine></package>')
        entry(archive, "OEBPS/nav.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><ol><li><a href="chapter.xhtml">The bright lighthouse shines.</a></li></ol></nav></body></html>')
        entry(archive, "OEBPS/chapter.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>The bright lighthouse shines.</title></head><body><h1>The bright lighthouse shines.</h1><p>The keeper watches the quiet sea. A gentle breeze crosses the harbor.</p></body></html>')


if __name__ == "__main__":
    main()
