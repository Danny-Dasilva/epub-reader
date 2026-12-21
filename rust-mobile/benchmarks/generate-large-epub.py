#!/usr/bin/env python3
"""Generate a reproducible, synthetic multi-chapter EPUB; no third-party text."""
import argparse
import hashlib
import zipfile
from pathlib import Path

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("output", type=Path)
p.add_argument("--chapters", type=int, default=24)
p.add_argument("--paragraphs", type=int, default=160)
a = p.parse_args()
if not 1 <= a.chapters <= 100 or not 1 <= a.paragraphs <= 1000:
    p.error("chapters must be 1–100 and paragraphs 1–1000")

def entry(archive, name, body, compression=zipfile.ZIP_DEFLATED):
    info = zipfile.ZipInfo(name, (2020, 1, 1, 0, 0, 0))
    info.compress_type = compression
    info.external_attr = 0o644 << 16
    archive.writestr(info, body.encode("utf-8"), compress_type=compression, compresslevel=6)

manifest = "".join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(a.chapters))
spine = "".join(f'<itemref idref="c{i}"/>' for i in range(a.chapters))
nav = "".join(f'<li><a href="c{i}.xhtml">Chapter {i + 1}</a></li>' for i in range(a.chapters))
a.output.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(a.output, "w") as archive:
    entry(archive, "mimetype", "application/epub+zip", zipfile.ZIP_STORED)
    entry(archive, "META-INF/container.xml", '<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="OEBPS/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    entry(archive, "OEBPS/book.opf", f'''<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:narrator:benchmark:synthetic</dc:identifier><dc:title>Synthetic Benchmark Book</dc:title><dc:creator>Narrator</dc:creator><dc:language>en</dc:language><meta property="dcterms:modified">2020-01-01T00:00:00Z</meta></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{manifest}</manifest><spine>{spine}</spine></package>''')
    entry(archive, "OEBPS/nav.xhtml", f'''<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><ol>{nav}</ol></nav></body></html>''')
    for chapter in range(a.chapters):
        paragraphs = []
        for paragraph in range(a.paragraphs):
            paragraphs.append(f'<p>Chapter {chapter + 1}, paragraph {paragraph + 1}: The reader walked across the quiet room and looked out at the changing sky. A <strong>careful observer</strong> noticed small details, while a distant clock marked the passing time. This synthetic passage has <em>enough repeated words</em> to exercise import, sentence splitting and search without external content.</p>')
        entry(archive, f"OEBPS/c{chapter}.xhtml", f'''<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter {chapter + 1}</title></head><body><h1>Chapter {chapter + 1}</h1>{''.join(paragraphs)}</body></html>''')
blob = a.output.read_bytes()
print(f"{a.output} bytes={len(blob)} sha256={hashlib.sha256(blob).hexdigest()} chapters={a.chapters} paragraphs_per_chapter={a.paragraphs}")
