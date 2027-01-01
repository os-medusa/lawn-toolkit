#!/usr/bin/env python3
"""Prepare the Lawn Wayland runtime overlay for GPUI Fast 0.1.24."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request

# Runtime source: GPUI Fast v0.1.24 (b1e7ad51e41173c6a7919c71bf0c7179395629e1)
# plus native presentation, output, configure and host lifecycle through
# fbff493070578059069b68b6ded3422dcfe2306d (GPU hint on the rendering connection).
# Standalone real-Wayland CI examples are not distributed in the registry overlay.
ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.1.24"
# Immutable crates.io checksums of the original 0.1.24 archives used by
# these patches, independent of the application's resolved Cargo.lock.
CRATE_CHECKSUMS = {
    "gpui-fast": "f7124dfc2d1ac20f672de5723b8bbe9d13e25e7c099854c80f9e8f9a86324c69",
    "gpui-fast-linux": "6cc51a31e5e6ced7a24010af692016d99c3748c5aaa00873e6f9179dd94e24ec",
    "gpui-fast-wgpu": "7df1e27a9689cb0d26b5107473baacd1210dae6ef12913b98f5f253a683731e9",
}


def prepare(destination, archives):
    destination = destination.absolute()
    if destination.exists() or destination.is_symlink():
        raise ValueError(f"destination already exists: {destination}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        staging = Path(tmp) / "patches"
        staging.mkdir()
        config = ["[patch.crates-io]"]
        for name, checksum in CRATE_CHECKSUMS.items():
            dirname = f"{name}-{VERSION}"
            archive = Path(tmp) / f"{dirname}.crate"
            if archives is not None:
                archive = archives / archive.name
            else:
                url = f"https://static.crates.io/crates/{name}/{archive.name}"
                with urllib.request.urlopen(url, timeout=60) as source, archive.open("wb") as out:
                    shutil.copyfileobj(source, out)
            with archive.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() != checksum:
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
