#!/usr/bin/env python3
"""Create a test EPUB whose first spoken sentence exceeds Leokani's 400-token limit."""
import argparse
import hashlib
from pathlib import Path
from zipfile import ZipFile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("source", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
if args.output.exists():
    parser.error("output already exists")
# The parser splits ordinary text at 200 characters. Single-letter names
# expand to more phoneme tokens than source characters, so this artificial
# 198-character sentence reaches the model limit without changing the parser.
sentence = ("w " * 99).strip() + "."
old = b"<h1>The bright lighthouse shines.</h1>"
new = ("<h1>" + sentence + "</h1>").encode()
with ZipFile(args.source) as original, ZipFile(args.output, "x") as output:
    for info in original.infolist():
        data = original.read(info.filename)
        if info.filename == "OEBPS/chapter1.xhtml":
            if data.count(old) != 1:
                raise ValueError("source fixture heading changed")
            data = data.replace(old, new)
        output.writestr(info, data)
print(f"{args.output} sha256={hashlib.sha256(args.output.read_bytes()).hexdigest()} sentence={sentence}")
