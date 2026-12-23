#!/usr/bin/env python3
"""List the Rust crates in the Android app with their licenses and copyright lines.

Run from anywhere; writes the list that the reader shows under About.
"""
import json
import pathlib
import re
import subprocess

root = pathlib.Path(__file__).resolve().parent.parent
app = root / "apps/android"
output = app / "gradle/app/src/main/assets/licenses/rust-crates.txt"
metadata = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "aarch64-linux-android"],
    cwd=app, check=True, capture_output=True, text=True).stdout)
# Build and test tools are not part of the app.
packages = {package["id"]: package for package in metadata["packages"]}
nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
shipped, waiting = set(), [metadata["resolve"]["root"]]
while waiting:
    package = waiting.pop()
    if package in shipped:
        continue
    shipped.add(package)
    waiting += [dependency["pkg"] for dependency in nodes[package]["deps"]
                if any(kind["kind"] is None for kind in dependency["dep_kinds"])]
lines = []
for package in sorted((packages[name] for name in shipped), key=lambda package: package["name"]):
    folder = pathlib.Path(package["manifest_path"]).parent
    if package["source"] is None and "vendor" not in folder.parts:
        continue
    owners = []
    for text in sorted(folder.iterdir()):
        if text.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|copyright)", text.name):
            for line in text.read_text(errors="replace").splitlines():
                line = line.strip(" #*/\t")
                if re.match(r"(?i)(copyright|\(c\)|©)\s*(\(c\)|©|\d{4}|the )", line) and line not in owners \
                        and not re.search(r"(?i)copyright (notice|holder|owner|law|license)", line):
                    owners.append(line)
    license = package["license"] or "see the crate"
    lines.append(f"{package['name']} {package['version']} ({license})" + "".join(f"\n  {owner}" for owner in owners[:4]))
output.write_text("\n".join(lines) + "\n")
print(f"{len(lines)} crates, {output.stat().st_size} bytes")
