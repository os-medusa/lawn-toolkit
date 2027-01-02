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
# plus presentation, output, configure, host lifecycle and advisory display
# instance labels through f837203be3caff8a9a70466ecb0fb8f4c0e8a80c.
# Separate reviewed local route-observation delta: GPUI candidate tree
# b2736899a208ff7612441d8afc3f56eb5f6c48c2 on that exact parent. This is
# not a new upstream commit or registry release. The original presentation
# patches remain unchanged; the additional delta observes the actual route
# of the existing connection without changing attach behavior or privileges.
# Separate local native window-constructor cleanup delta: reviewed GPUI
# tree 2234331b70098022f52f41452714faaad2010b24 on the above route tree.
# This is ownership/teardown only, not a new upstream release or role path.
# Separate local scoped-host observation delta: reviewed GPUI tree
# 647f1de2308a2b026649bb7e1d63799f6239b4ac on the constructor-cleanup tree.
# Canonical XML copied verbatim from os-medusa/lawn-compositor commit
# 4c625c5c03a845424af54becbb8591887ed0496e, protocols/*.xml. The Wayland-only
# normalized manifest uses the existing bitflags 2 dependency for generated
# child schema types; none of those child requests is sent by the runtime.
# No new route, role preparation, child binding or authority is activated.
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
# Exact separate local patch bytes, applied only after the existing patches.
ROUTE_OBSERVATION_CHECKSUMS = {
    "gpui-fast": "b844f7b5130f84909e299ce76ecb2ede7459ea2400a26873e636e493c059dbfd",
    "gpui-fast-linux": "dca3b10dcc6a24c41c2a19a71e7408b99d5ce41cb2847a7df0b6f4935cf8f00d",
}
# Applied to the Linux crate after its existing presentation and route patches.
WINDOW_INIT_CHECKSUM = "b6091dc0995c9c2ac6897439fb10f4c28262a378edea386302e652f0e19dd127"
# Applied after each exact previous overlay delta.
SHELL_HOST_OBSERVATION_CHECKSUMS = {
    "gpui-fast": "fb586ffa9cc255d7e1ed4fd8e3ee468cf00bcf6f607a17bd769d70f16d491f42",
    "gpui-fast-linux": "56a50c230eeef0834e6e015557926f2fffe8adc3e547c6f8f18facb1cf0be7ff",
}


INHERITED_STARTUP_CHECKSUMS = {
    "gpui-fast": "9a6f0da71010e7c57de7762a7116876addd32392c8b4b2cbc4b97e8bd3d79c7d",
    "gpui-fast-linux": "c8b1915a1afcb5c90803f0f060f2b868e6495dec75026f734f6ce3cee8de8491",
}


PASSIVE_ROLE_CHECKSUMS = {
    "gpui-fast": "8f568ff57f520beca4518c4633fd1cb6ae77744ce9b0aaa475abce18b1d8abf8",
    "gpui-fast-linux": "d70f55a57429b7bca04b7dae1d775f6654bfa73ba6830f52a4c46d915202a044",
}


GEOMETRY_OBSERVER_CHECKSUMS = {
    "gpui-fast": "08cc42e05eb3c54ac99ae1080bc0251ba62c41b40859711a434d56dcb4a91b47",
    "gpui-fast-linux": "103ca3af591eb9d8bac83fd0a828d8561b8e867eda61cb7e713b0a0d8bb6781d",
}


ACCEPTED_READERS_CHECKSUMS = {
    "gpui-fast": "ae4335c6b5f2efec04426a005e65b12ee975e3a71af946c9b841ffc53b41931f",
    "gpui-fast-linux": "473beae9776cddf5de4ba821ceb4ac9c7c7d784ce8b395270cdd4602f77c12f1",
}


SCOPED_FRAME_CHECKSUMS = {
    "gpui-fast": "95e342e6a752c20fedc3b1f708e51e1497a6f9d4dbadc3c4e0370133de42be24",
    "gpui-fast-linux": "79be3400916b6a475d35e67d00b1c9709e21000c4be2327d70a417c08d4279e5",
}


PANEL_METADATA_CHECKSUMS = {
    "gpui-fast": "3f1742fad27cd33197d98d90a23ed8c6d4fb5e79d29353174991e1432cd2bafd",
    "gpui-fast-linux": "66f2d270a94c7ddd21cf978459dccc27ee07c579798ce6a6490187cb407832b5",
}


DOCK_TASK_METADATA_CHECKSUMS = {
    "gpui-fast": "b4a1e78b3cb8afe27641d2b36f26dc25aec5375b59bcd139136df8ef6c73c55f",
    "gpui-fast-linux": "2542a055e2c37eca72f81b6af3043737a37ce9bc1aae5d3fcf4b7776354103a6",
}


PANEL_OPTIONAL_READERS_CHECKSUMS = {
    "gpui-fast": "736e589921a6a77a0c349d80a64397b90be018e4fb7bb5e7bdfdb582bf26351b",
    "gpui-fast-linux": "c578de06e12f76291e2ed5132ead90f641a068ccc5ab5eba76bd624c913af1fb",
}


EDGE_PLACEMENT_CHECKSUMS = {
    "gpui-fast": "5c35dd857efe6b69909c1bc2d59527e9543f6d65bd2cc5357773b83471efdcde",
    "gpui-fast-linux": "b91448b76600d854595b4d26a36d6cdc32be8d1e026fb00583c767d2fdacf240",
}


TRANSIENT_CHECKSUMS = {'gpui-fast': '8b98f5c31f56f2bbb41401e1829ab1417ba805e6de5106d73424c21b120083c4', 'gpui-fast-linux': '2adb6a77bbe66537f9656a9f95e7b897bfa3fc4c637a3273eb75a8eee19ad9e7'}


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
            if name in ROUTE_OBSERVATION_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-route-observation.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != ROUTE_OBSERVATION_CHECKSUMS[name]:
                    raise ValueError(f"unexpected route observation patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name == "gpui-fast-linux":
                local = (ROOT / "patches" / f"{dirname}-window-init.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != WINDOW_INIT_CHECKSUM:
                    raise ValueError(f"unexpected window constructor cleanup patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name in SHELL_HOST_OBSERVATION_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-shell-host-observation.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != SHELL_HOST_OBSERVATION_CHECKSUMS[name]:
                    raise ValueError(f"unexpected shell host observation patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name in INHERITED_STARTUP_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-inherited-startup.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != INHERITED_STARTUP_CHECKSUMS[name]:
                    raise ValueError(f"unexpected inherited startup patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name in PASSIVE_ROLE_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-passive-role.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != PASSIVE_ROLE_CHECKSUMS[name]:
                    raise ValueError(f"unexpected passive role patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name in GEOMETRY_OBSERVER_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-geometry-observer.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != GEOMETRY_OBSERVER_CHECKSUMS[name]:
                    raise ValueError(f"unexpected geometry observer patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name in ACCEPTED_READERS_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-accepted-readers.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != ACCEPTED_READERS_CHECKSUMS[name]:
                    raise ValueError(f"unexpected accepted readers patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            if name in SCOPED_FRAME_CHECKSUMS:
                local = (ROOT / "patches" / f"{dirname}-scoped-frame.patch").read_bytes()
                if hashlib.sha256(local).hexdigest() != SCOPED_FRAME_CHECKSUMS[name]:
                    raise ValueError(f"unexpected scoped frame patch checksum: {name} {VERSION}")
                subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                               cwd=staging / dirname, input=local, check=True)
            for metadata, expected in (("panel-metadata", PANEL_METADATA_CHECKSUMS),
                                       ("dock-task-metadata", DOCK_TASK_METADATA_CHECKSUMS),
                                       ("panel-optional-readers", PANEL_OPTIONAL_READERS_CHECKSUMS),
                                       ("edge-placement", EDGE_PLACEMENT_CHECKSUMS),
                                       ("transient", TRANSIENT_CHECKSUMS)):
                if name in expected:
                    local = (ROOT / "patches" / f"{dirname}-{metadata}.patch").read_bytes()
                    if hashlib.sha256(local).hexdigest() != expected[name]:
                        raise ValueError(f"unexpected {metadata} patch checksum: {name} {VERSION}")
                    subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"],
                                   cwd=staging / dirname, input=local, check=True)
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
