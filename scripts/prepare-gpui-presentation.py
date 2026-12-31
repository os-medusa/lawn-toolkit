#!/usr/bin/env python3
"""Prepare the presentation-enabled GPUI Fast 0.1.24 crates outside Cargo's cache."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import urllib.request

# Runtime source: GPUI Fast v0.1.24 (b1e7ad51e41173c6a7919c71bf0c7179395629e1)
# plus Lawn presentation changes through candidate bfde19045279025c6791aabcbb0a5a05d1abc6de.
# The standalone real-Wayland CI example is not part of the registry overlay.
ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.1.24"
CRATES = ("gpui-fast", "gpui-fast-linux", "gpui-fast-wgpu")


def prepare(destination, archives):
    destination = destination.absolute()
    if destination.exists() or destination.is_symlink():
        raise ValueError(f"destination already exists: {destination}")
    packages = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        staging = Path(tmp) / "patches"
        staging.mkdir()
        config = ["[patch.crates-io]"]
        for name in CRATES:
            [package] = [p for p in packages if p["name"] == name and p["version"] == VERSION]
            dirname = f"{name}-{VERSION}"
            archive = Path(tmp) / f"{dirname}.crate"
            if archives is not None:
                archive = archives / archive.name
            else:
                url = f"https://static.crates.io/crates/{name}/{archive.name}"
                with urllib.request.urlopen(url, timeout=60) as source, archive.open("wb") as out:
                    shutil.copyfileobj(source, out)
            with archive.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() != package["checksum"]:
                    raise ValueError(f"unexpected checksum: {name} {VERSION}")
            with tarfile.open(archive, "r:gz") as tar:
                tar.extractall(staging, filter="data")
            with (ROOT / "patches" / f"{dirname}-presentation.patch").open("rb") as patch:
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, stdin=patch, check=True)
            path = json.dumps(str(destination / dirname), ensure_ascii=False)
            config.append(f"{name} = {{ path = {path} }}")
        (staging / "patch.toml").write_text("\n".join(config) + "\n")
        staging.rename(destination)
    return destination / "patch.toml"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path, help="fresh directory for the patched sources")
    parser.add_argument("--archives", type=Path, help="read original .crate files here instead of downloading")
    args = parser.parse_args()
    try:
        print(prepare(args.destination, args.archives))
    except (OSError, ValueError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        parser.exit(1, f"could not prepare GPUI for presentation: {exc}\n")
