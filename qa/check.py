"""Verify an Orbit Installer PE without running it. Python 3.9+, stdlib only."""
from pathlib import Path
from hashlib import sha256
from struct import unpack_from
import argparse
import json
import re

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
LOCK = ROOT / "qa" / "release.json"
BINARY = "OrbitInstaller-1.2.0-Setup.exe"


def require(ok, text):
    if not ok:
        raise ValueError(text)


def read(path):
    require(not path.is_symlink() and path.is_file(), f"Not a regular file: {path.name}")
    require(1024 <= path.stat().st_size <= 480 * 1024**2, f"Bad file length: {path.name}")
    return path.read_bytes()


def catalog():
    found = {}
    for line in (ASSETS / "catalog.tsv").read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        key, _, version, name, digest, _, _ = line.split("\t")
        require(re.fullmatch(r"[a-z0-9]{3,40}", key), "Bad id")
        require(re.fullmatch(r"[A-Za-z0-9]+-\d+\.\d+\.\d+-Setup\.exe", name), "Bad filename")
        require(name.split("-")[0].lower() == key and name.endswith(f"-{version}-Setup.exe"), "Wrong version")
        require(re.fullmatch(r"[a-f0-9]{64}", digest), "Bad digest")
        require(name not in found, "Duplicate file")
        found[name] = digest
    require(found == {
        "OrbitDesk-0.4.0-Setup.exe": "d311b92ae2a66e13da152760cee159ccfb5334b87a8f0648e0ab46e7d1c86773",
        "OrbitVPN-0.3.8-Setup.exe": "72340aaccc8548db52723f32de1e7121ef72b6f530d5ea2aa1f8d8e0336bb99a",
    }, "This release must contain only the two pinned original installers")
    return found


def pe(data, selector=False):
    require(len(data) >= 1024 and data.startswith(b"MZ"), "Not PE")
    h = unpack_from("<I", data, 60)[0]
    require(64 <= h <= len(data) - 96, "Bad PE offset")
    require(data[h:h+6] == b"PE\0\0\x64\x86", "Not x86-64 PE")
    require(data[h+24:h+26] == b"\x0b\x02" and data[h+92:h+94] == b"\x02\0", "Not Windows GUI")
    if not selector:
        return
    require(unpack_from("<H", data, h+94)[0] & 0x140 == 0x140, "Expected ASLR + NX")
    start = h + 24 + unpack_from("<H", data, h+20)[0]
    for i in range(unpack_from("<H", data, h+6)[0]):
        at = start + i*40
        if data[at:at+8].rstrip(b"\0") == b".rsrc":
            n, p = unpack_from("<II", data, at+16)
            require(n > 0 and p+n <= len(data), "Resource length")
            resources = data[p:p+n]
            require(b'level="asInvoker"' in resources, "Missing asInvoker")
            require(BINARY.encode("utf-16le") in resources, "Bad EXE version resource")
            require((ASSETS / "NOTICES.txt").read_bytes() in resources, "Missing component notices")
            return
    raise ValueError("Missing .rsrc")


def inspect(data, built=False):
    pe(data, selector=True)
    records = catalog()
    summary = {"file": BINARY, "size": len(data), "sha256": sha256(data).hexdigest(), "packages": {}}
    if not built:
        lock = json.loads(LOCK.read_text(encoding="utf-8"))
        for field in ("file", "size", "sha256"):
            require(summary[field] == lock[field], f"Release {field} mismatch")
        require(set(records) == set(lock["packages"]), "Unexpected package set")
    pieces = {}
    intervals = []
    for name, digest in records.items():
        if built:
            original = read(ROOT / "payloads" / name)
            start, size = data.find(original), len(original)
        else:
            rec = lock["packages"][name]
            start, size = rec["offset"], rec["size"]
        require(start >= 1024 and size >= 1024 and start+size <= len(data), f"Missing or incomplete: {name}")
        require(all(start+size <= a or b <= start for a,b in intervals), "Overlapping payloads")
        intervals.append((start, start+size))
        contents = data[start:start+size]
        require(sha256(contents).hexdigest() == digest, f"Payload SHA-256 mismatch: {name}")
        pe(contents)
        require(data.find(contents) == start and data.find(contents, start+1) == -1, f"Duplicate: {name}")
        summary["packages"][name] = {"offset": start, "size": size, "sha256": digest}
        pieces[name] = contents
    if not built:
        require(summary == lock, "Release catalog mismatch")
    return summary, pieces


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--restore", type=Path, help="restore verified installers into a NEW directory")
    modes.add_argument("--built", action="store_true", help="compare a local build to trusted payloads/, output JSON")
    args = parser.parse_args()
    summary, pieces = inspect(read(args.exe), args.built)
    if args.restore is not None:
        # Only a verified release, never arbitrary content, and no existing directory.
        args.restore.mkdir(mode=0o700, exist_ok=False)
        for name, raw in pieces.items():
            dest = args.restore / name
            with dest.open("xb") as f:
                f.write(raw)
            require(read(dest) == raw, f"Read-back failed: {name}")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as err:
        raise SystemExit(f"Verification failed: {err}")
