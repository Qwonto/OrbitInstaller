"""Allowlist the repository files in a clean source archive. Does not publish."""
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
from hashlib import sha256
from check import ROOT, BINARY, inspect, read, require

DEST = ROOT / "dist"
SOURCE = DEST / BINARY.replace("-Setup.exe", "-source.zip")
files = [".gitattributes", ".gitignore", "Cargo.toml", "Cargo.lock", "README.md", "RELEASE-NOTES.md", "build.rs",
         "assets/art.rs", "assets/catalog.tsv", "assets/orbit.manifest", "assets/orbit.rc",
         "assets/NOTICES.txt", "docs/build.md", "docs/preview.png", "docs/vpn.png",
         "qa/check.py", "qa/notices.py", "qa/package.py", "qa/release.json"]
files += [f"src/{name}.rs" for name in ("catalog", "main", "raster", "stage", "tests", "ui", "window")]

if __name__ == "__main__":
    result, _ = inspect(read(DEST / BINARY))
    require(result["sha256"] in (ROOT / "README.md").read_text(encoding="utf-8"), "README checksum")
    with ZipFile(SOURCE, "w", compression=ZIP_DEFLATED, compresslevel=9) as archive:
        for name in sorted(files):
            src = ROOT/name
            require(src.is_file() and not src.is_symlink(), f"Not a file: {name}")
            raw = src.read_bytes()
            if src.suffix != ".png":
                require(not any(fragment in raw for fragment in (b"/workspace/" + b"scratch/", b"/home/" + b"agent/")), "Local paths")
                raw.decode("utf-8")
            entry = ZipInfo(name, date_time=(2020, 1, 1, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = (0o100644 << 16)
            archive.writestr(entry, raw, compress_type=ZIP_DEFLATED, compresslevel=9)
    with ZipFile(SOURCE) as archive:
        require(archive.testzip() is None and sorted(archive.namelist()) == sorted(files), "Source archive")
    print(SOURCE.name, SOURCE.stat().st_size, sha256(SOURCE.read_bytes()).hexdigest())
