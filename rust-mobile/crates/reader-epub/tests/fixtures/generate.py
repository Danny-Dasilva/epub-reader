"""Recreate small EPUB 2/3 fixtures using only Python's standard library."""
from pathlib import Path
from zipfile import ZipFile, ZIP_STORED, ZIP_DEFLATED

ROOT = Path(__file__).parent
CONTAINER = '''<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OPS/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>'''
CHAPTER = '''<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Test</title></head><body><h1>First</h1><p>Hello <em>café</em> 🐈. Next sentence!</p><p><img src="../images/p.png" alt="small image"/></p></body></html>'''
IMAGE_ONLY = '''<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><img src="../images/p.png" alt="cover"/></body></html>'''
PNG = bytes.fromhex('89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000a49444154789c6360000000020001e221bc330000000049454e44ae426082')

def make(version):
    navitem = '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>' if version == 3 else '<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>'
    spine = '<spine>' if version == 3 else '<spine toc="ncx">'
    opf = f'''<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="{version}.0" unique-identifier="uid"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Fixture {version}</dc:title><dc:creator>Example</dc:creator><dc:identifier id="uid">fixture-{version}</dc:identifier><dc:language>en</dc:language></metadata><manifest>{navitem}<item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="text/image.xhtml" media-type="application/xhtml+xml"/><item id="pic" href="images/p.png" media-type="image/png"/></manifest>{spine}<itemref idref="c1"/><itemref idref="c2"/></spine></package>'''
    nav = '''<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li id="part"><a href="text/ch1.xhtml">Part one</a><ol><li><a href="text/ch1.xhtml#s">Nested chapter</a></li></ol></li><li><a href="text/image.xhtml">Picture</a></li></ol></nav></body></html>'''
    ncx = '''<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap><navPoint id="part"><navLabel><text>Part one</text></navLabel><content src="text/ch1.xhtml"/><navPoint id="child"><navLabel><text>Nested chapter</text></navLabel><content src="text/ch1.xhtml#s"/></navPoint></navPoint><navPoint id="picture"><navLabel><text>Picture</text></navLabel><content src="text/image.xhtml"/></navPoint></navMap></ncx>'''
    with ZipFile(ROOT / f'epub{version}-nested.epub', 'w') as z:
        z.writestr('mimetype', 'application/epub+zip', compress_type=ZIP_STORED)
        for name, data in [('META-INF/container.xml', CONTAINER), ('OPS/package.opf', opf), ('OPS/text/ch1.xhtml', CHAPTER), ('OPS/text/image.xhtml', IMAGE_ONLY), ('OPS/images/p.png', PNG), (('OPS/nav.xhtml' if version == 3 else 'OPS/toc.ncx'), (nav if version == 3 else ncx))]:
            z.writestr(name, data, compress_type=ZIP_DEFLATED)

for v in (2,3): make(v)
