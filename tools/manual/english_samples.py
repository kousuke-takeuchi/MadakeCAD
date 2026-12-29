"""Write the English copies of the sample drawings and tables: manual/samples/en/.

Usage: python tools/manual/english_samples.py [--check]
The words are in manual/samples/en/strings.json. Everything else in the drawings stays the same.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

SAMPLES = Path(__file__).resolve().parents[2] / "manual" / "samples"
JAPANESE = re.compile("[ぁ-んァ-ヶ一-龠々]")


def translate(value, words: dict[str, str], missing: set[str]):
    """Copy a JSON value with its Japanese strings replaced; collect the strings without a translation."""
    if isinstance(value, dict):
        return {key: translate(item, words, missing) for key, item in value.items()}
    if isinstance(value, list):
        return [translate(item, words, missing) for item in value]
    if isinstance(value, str) and JAPANESE.search(value):
        if value not in words:
            missing.add(value)
        return words.get(value, value)
    return value


def main(argv: list[str] | None = None) -> int:
    """Write or check the copies; 1 when a word is missing or a copy is stale."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="only compare")
    args = parser.parse_args(argv)
    words = json.loads((SAMPLES / "en" / "strings.json").read_text(encoding="utf-8"))
    missing: set[str] = set()
    stale = []
    for source in sorted([*SAMPLES.glob("*.mdkproj"), *SAMPLES.glob("*.csv")]):
        if source.suffix == ".csv":
            # The headings stay: the app writes them in Japanese in every language.
            heading, *lines = source.read_bytes().decode("utf-8").split("\n")
            rows = translate([line.split(",") for line in lines], words, missing)
            if any("," in cell or '"' in cell for row in rows for cell in row):
                raise ValueError(f"{source.name}: a cell with a comma or a quotation mark needs the csv module")
            text = "\n".join([heading, *(",".join(row) for row in rows)])
        else:
            project = translate(json.loads(source.read_text(encoding="utf-8")), words, missing)
            text = json.dumps(project, ensure_ascii=False, indent=2)
        target = SAMPLES / "en" / source.name
        if args.check:
            if not target.exists() or target.read_bytes() != text.encode("utf-8"):
                stale.append(target.name)
        else:
            target.write_bytes(text.encode("utf-8"))
    for word in sorted(missing):
        print(f"no English text in strings.json: {word}", file=sys.stderr)
    for name in stale:
        print(f"stale: samples/en/{name}; run tools/manual/english_samples.py", file=sys.stderr)
    return 1 if missing or stale else 0


if __name__ == "__main__":
    sys.exit(main())
