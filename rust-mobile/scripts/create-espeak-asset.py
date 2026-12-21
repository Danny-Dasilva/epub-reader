#!/usr/bin/env python3
"""Package the compiled eSpeak data in a deterministic APK asset ZIP."""
import hashlib
import sys
import zipfile
from pathlib import Path

if len(sys.argv) != 3:
    raise SystemExit("usage: create-espeak-asset.py ESPEAK_DATA_DIR OUTPUT.zip")
source, output = map(Path, sys.argv[1:])
if not (source / 'en_dict').is_file() or not (source / 'phondata').is_file():
    raise SystemExit('eSpeak data directory is incomplete')
output.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(output, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
    for path in sorted(source.rglob('*')):
        if path.is_symlink():
            raise SystemExit(f'symlink not supported in data: {path}')
        if path.is_file():
            info = zipfile.ZipInfo('espeak-ng-data/' + path.relative_to(source).as_posix(), (1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            archive.writestr(info, path.read_bytes())
digest = hashlib.sha256(output.read_bytes()).hexdigest()
output.with_suffix('.sha256').write_text(digest + '\n', encoding='ascii')
print(f'{output}: {digest}')
