#!/usr/bin/env python3
"""Regenerate and compare the pinned Cutefish C++ palette, without Skia."""
import argparse
from pathlib import Path
import subprocess
import tempfile

REFERENCE = "b7f50cfaec9c6a78c5591e34afbeadcead5c2765"
ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("checkout", type=Path)
args = parser.parse_args()
checkout = args.checkout.resolve()
head = subprocess.check_output(["git", "-C", checkout, "rev-parse", "HEAD"], text=True).strip()
if head != REFERENCE:
    raise SystemExit(f"Expected Cutefish Toolkit {REFERENCE}, got {head}")

with tempfile.TemporaryDirectory() as temp:
    temp = Path(temp)
    # Compile the original two palette constructors and pure color code.
    # Only stub the app-level current theme/generation needed for linking.
    theme = (checkout / "src/ui/theme.cpp").read_text()
    constructors = theme[theme.index("Theme Theme::light()"):theme.index("const Theme& Theme::current()")]
    (temp / "theme.cpp").write_text(
        '#include "ui/theme.h"\nnamespace cutefish::ui {\n' + constructors +
        "\nconst Theme& Theme::current() { static Theme t=Theme::light(); return t; }\n"
        "uint64_t Theme::generation() { return 0; }\n}\n"
    )
    (temp / "dump.cpp").write_text(r'''
#include <cstdio>
#include "ui/color_provider.h"
using namespace cutefish::ui;
int main() {
    for (const Theme& theme : {Theme::light(), Theme::dark()}) {
        ColorProvider provider(theme);
        enum class Id : uint16_t {};
        for (uint16_t id = 0; id < uint16_t(ColorId::ToolkitEnd); ++id)
            printf("%08x\n", provider.get(Id(id)).argb());
    }
}
''')
    subprocess.run(
        ["c++", "-std=c++20", "-I" + str(checkout / "src"),
         str(temp / "dump.cpp"), str(temp / "theme.cpp")] +
        [str(checkout / "src/ui" / (name + ".cpp"))
         for name in ["geometry", "color_provider", "color_mixer", "toolkit_colors"]] +
        ["-o", str(temp / "dump")], check=True
    )
    upstream = subprocess.check_output([temp / "dump"])
    expected = (ROOT / "tests/data/upstream_palette.argb").read_bytes()
    if upstream != expected:
        raise SystemExit("The reference palette differs from the test fixture")
    print(f"Verified {len(upstream.splitlines())} colors against pinned C++ source.")
