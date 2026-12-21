import zipfile,sys
from pathlib import Path
out=Path(sys.argv[1]); chapters=12; n=120
names=['The northern shore','The autumn garden','The quiet valley','The old lantern','A distant harbor','The silver meadow','A gentle morning','The hidden pathway','A winter evening','The open window','The silent forest','A final journey']
def entry(z,name,text,method=zipfile.ZIP_DEFLATED):
 info=zipfile.ZipInfo(name,(2020,1,1,0,0,0));info.compress_type=method;info.external_attr=0o644<<16;z.writestr(info,text.encode(),compress_type=method,compresslevel=6)
manifest=''.join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(chapters))
spine=''.join(f'<itemref idref="c{i}"/>' for i in range(chapters))
nav=''.join(f'<li><a href="c{i}.xhtml">{title}</a></li>' for i,title in enumerate(names))
paragraphs=[]
for i in range(n):
  p='<p>The reader walked across the quiet room and watched the changing sky. A <strong>careful observer</strong> noticed small details while a distant clock marked the passing time. The café was warm and the evening seemed peaceful.</p>'
  paragraphs.append(p)
with zipfile.ZipFile(out,'w') as z:
 entry(z,'mimetype','application/epub+zip',zipfile.ZIP_STORED)
 entry(z,'META-INF/container.xml','<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="OEBPS/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
 entry(z,'OEBPS/book.opf',f'<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:narrator:parity-fixture</dc:identifier><dc:title>Synthetic Prose</dc:title><dc:creator>Narrator</dc:creator><dc:language>en</dc:language><meta property="dcterms:modified">2020-01-01T00:00:00Z</meta></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{manifest}</manifest><spine>{spine}</spine></package>')
 entry(z,'OEBPS/nav.xhtml',f'<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><ol>{nav}</ol></nav></body></html>')
 for i,title in enumerate(names):entry(z,f'OEBPS/c{i}.xhtml',f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{title}</title></head><body><h1>{title}</h1>{"".join(paragraphs)}</body></html>')
