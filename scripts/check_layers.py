#!/usr/bin/env python3
"""Check the layering of the core crates and of the model layer inside `madake-base`.

`madake-base` depends on no workspace crate, and `madake-layout`, `madake-interop` and
`madake-output` depend only on `madake-base`, dev-dependencies included. A dev-dependency
pointing up would not be a cargo error, but it would bring back the rebuild chain for tests.

Inside `madake-base`, the modules of the model layer (`MODEL_LAYER`) may name only each other in
production code. Code under `#[cfg(test)]` is exempt.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

ALLOWED = {
    "madake-base": set(),
    "madake-layout": {"madake-base"},
    "madake-interop": {"madake-base"},
    "madake-output": {"madake-base"},
}

BASE_SRC = ROOT / "src-tauri/crates/madake-base/src"

# Stored data and the small helpers it needs: the future `madake-model` crate.
MODEL_LAYER = {
    "block_spec",
    "cable_content",
    "caption",
    "device",
    "diagnostic",
    "lang",
    "electrical_data",
    "geometry",
    "harness",
    "model",
    "numbering_rule",
    "plc_options",
    "shape",
    "strip_content",
    "connection_content",
    "stroke_font",
    "text_color",
    "timer",
    "wire_number",
}
# Items `lib.rs` itself defines, usable from any layer.
ROOT_ITEMS = {"CoreError", "Result"}

COMMENT_OR_LITERAL = re.compile(
    r"""//[^\n]*|/\*.*?\*/|\br(\#*)".*?"\1|"(?:\\.|[^"\\])*"|""" + r"""|'(?:\\[^']+|[^\\'])'""", re.S)
TEST_ATTR = re.compile(r"#\[cfg\(test\)\]")


def production_code(source):
    """The source without comments, literals and `#[cfg(test)]` items (line numbers kept)."""
    code = COMMENT_OR_LITERAL.sub(lambda m: "\n" * m.group().count("\n"), source)
    while attr := TEST_ATTR.search(code):
        depth, end = 0, attr.end()
        while end < len(code):
            char = code[end]
            depth += (char in "{([") - (char in "})]")
            end += 1
            if depth < 0 or (depth == 0 and char in "};"):
                break
        code = code[:attr.start()] + "\n" * code.count("\n", attr.start(), end) + code[end:]
    return code


def named_in_group(code, start):
    """The first path segment of every entry of the `{...}` group that opens at `start`."""
    depth, entry, names = 0, "", []
    for char in code[start:]:
        depth += (char == "{") - (char == "}")
        if depth == 0 or (depth == 1 and char == ","):
            names += re.findall(r"\w+|\*", entry)[:1]
            entry = ""
            if depth == 0:
                break
        elif not (depth == 1 and char == "{"):
            entry += char
    return names


def model_layer_errors():
    modules = {p.stem for p in BASE_SRC.glob("*.rs")} - {"lib"}
    errors = []
    for name in sorted(MODEL_LAYER):
        path = BASE_SRC / f"{name}.rs"
        if not path.exists():
            errors.append(f"{name}: in MODEL_LAYER but {path.relative_to(ROOT)} does not exist")
            continue
        code = production_code(path.read_text(encoding="utf-8"))
        for match in re.finditer(r"\b(crate|super)\s*::\s*(\{|\*|\w+)", code):
            root, segment = match.groups()
            targets = named_in_group(code, match.start(2)) if segment == "{" else [segment]
            line = code.count("\n", 0, match.start()) + 1
            for target in targets:
                # `super::x` in an inline module can name an item of this file, not a module
                if root == "super" and target not in modules:
                    continue
                if target not in MODEL_LAYER | ROOT_ITEMS:
                    errors.append(f"{path.relative_to(ROOT)}:{line}: model layer module "
                                  f"`{name}` must not use `{root}::{target}`")
    return errors


def main():
    raw = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1",
         "--manifest-path", str(ROOT / "src-tauri/Cargo.toml")],
        capture_output=True, text=True, check=True,
    ).stdout
    packages = {p["name"]: p for p in json.loads(raw)["packages"]}
    errors = []
    for name, allowed in ALLOWED.items():
        if name not in packages:
            errors.append(f"{name}: not in the workspace")
            continue
        for dep in packages[name]["dependencies"]:
            if dep["name"] in packages and dep["name"] not in allowed:
                errors.append(f"{name} must not depend on {dep['name']} ({dep['kind'] or 'normal'})")
    errors += model_layer_errors()
    for error in errors:
        print(error)
    if errors:
        sys.exit(1)
    print("crate layers ok, model layer ok")


if __name__ == "__main__":
    main()
