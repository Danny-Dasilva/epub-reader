#!/usr/bin/env python3
"""Check Android arm64 ELF load segments and, when needed, APK ZIP alignment."""
import argparse
from pathlib import Path
import subprocess
import tempfile
import zipfile

PAGE_SIZE = 16 * 1024


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path)
    parser.add_argument("--readelf", required=True, help="NDK llvm-readelf executable")
    parser.add_argument("--zipalign", help="Android SDK zipalign executable")
    args = parser.parse_args()
    errors = []
    uncompressed = False
    with zipfile.ZipFile(args.apk) as apk, tempfile.TemporaryDirectory(prefix="narrator-elf-check-") as directory:
        libs = [entry for entry in apk.infolist()
                if entry.filename.startswith("lib/arm64-v8a/") and entry.filename.endswith(".so")]
        if not libs:
            raise SystemExit("No arm64 libraries found in APK")
        for entry in libs:
            uncompressed |= entry.compress_type == zipfile.ZIP_STORED
            path = Path(directory) / Path(entry.filename).name
            path.write_bytes(apk.read(entry))
            result = subprocess.run([args.readelf, "-lW", str(path)], capture_output=True, text=True, check=True)
            loads = [line.split() for line in result.stdout.splitlines() if line.lstrip().startswith("LOAD ")]
            if not loads:
                errors.append(f"{entry.filename}: no ELF load segments")
                continue
            valid = True
            for load in loads:
                try:
                    offset, address, alignment = int(load[1], 16), int(load[2], 16), int(load[-1], 16)
                except (ValueError, IndexError):
                    valid = False
                    break
                if alignment < PAGE_SIZE or (address - offset) % PAGE_SIZE != 0:
                    valid = False
                    break
            print(f"{entry.filename}: {'16 KB aligned' if valid else 'NOT 16 KB aligned'}")
            if not valid:
                errors.append(f"{entry.filename}: incompatible ELF load alignment")
    if uncompressed:
        if not args.zipalign:
            errors.append("uncompressed native libraries require --zipalign to verify APK alignment")
        elif subprocess.run([args.zipalign, "-c", "-P", "16", "4", str(args.apk)]).returncode:
            errors.append("APK ZIP alignment check failed")
    else:
        print("Native libraries are compressed; uncompressed-library ZIP alignment does not apply.")
    if errors:
        raise SystemExit("\n".join(errors))
    print("ELF and applicable APK alignment checks passed. Runtime validation is still required.")


if __name__ == "__main__":
    main()
