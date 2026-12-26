#!/usr/bin/env python3
"""Check the layering of the core crates.

`madake-base` depends on no workspace crate, and `madake-layout`, `madake-interop` and
`madake-output` depend only on `madake-base`, dev-dependencies included. A dev-dependency
pointing up would not be a cargo error, but it would bring back the rebuild chain for tests.
"""

import json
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
    for error in errors:
        print(error)
    if errors:
        sys.exit(1)
    print("crate layers ok")


if __name__ == "__main__":
    main()
