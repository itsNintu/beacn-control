"""Collect license files from the locked crates used by the Linux build."""
import json
from pathlib import Path
import subprocess

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
    "--filter-platform", "x86_64-unknown-linux-gnu",
]))
print("This software is based in part on the work of the Independent JPEG Group.")
for package in metadata["packages"]:
    if package["source"] is None:
        continue
    root = Path(package["manifest_path"]).parent
    licenses = sorted(p for p in root.glob("LICENSE*") if p.is_file())
    if not licenses:
        raise RuntimeError(f"Check license files for {package['name']}")
    print(f"\n{'=' * 72}\n{package['name']} {package['version']}  ({package['license']})")
    for notice in licenses + sorted(root.glob("NOTICE*")):
        print(f"\n{notice.name}\n{notice.read_text()}")
