"""Keep the English translation of the manual in step with the Japanese pages.

The Japanese pages are the source. Their sentences are the message ids of
``manual/locales/en/LC_MESSAGES/manual.po``; the English manual is built from that file.

Usage:
  python tools/manual/translate.py --check          fail when a sentence has no English text, or the file is stale
  python tools/manual/translate.py --todo DIR       write the sentences to translate as DIR/<area>.jsonl
  python tools/manual/translate.py --fill FILE...   take {"ja": ..., "en": ...} lines into the file
"""

from __future__ import annotations

import argparse
import io
import json
import re
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

from babel.messages.catalog import Catalog
from babel.messages.pofile import read_po, write_po

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "manual"
PO = SOURCE / "locales" / "en" / "LC_MESSAGES" / "manual.po"
LOCALES = ROOT / "src" / "locales"
JAPANESE = re.compile("[ぁ-んァ-ヶ一-龠々]")
# A screen label in the Japanese text: ［保存］. A message or an input: 「保存しました」.
QUOTED = re.compile(r"［([^［］]+)］|「([^「」]+)」")
# Japanese that the English text keeps on purpose: output that the app writes in Japanese in every language,
# headings of its CSV files, and the names of the languages.
KEPT = (
    "madake: MadakeCADアプリが起動していません (127.0.0.1:9310 に接続できませんでした)。",
    "アプリを起動してから再実行してください。別ポートで起動している場合は --port を指定します。",
    "線色,線径sq,電線品番,備考", "アドレス,信号名,コメント",
    "操作した機器", "コイルによる動作", "赤 / 黒", "直流", "日本語", "中文",
)
HEADER = "# English translation of the MadakeCAD manual. Edit with tools/manual/translate.py or by hand.\n"


def extract() -> dict[str, list[str]]:
    """Collect the Japanese sentences of the manual.

    Returns:
        Sentence to the pages that use it, both in reading order of the page names.

    Raises:
        subprocess.CalledProcessError: If Sphinx fails.
    """
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run(
            [sys.executable, "-m", "sphinx", "-q", "-j", "4", "-b", "gettext", "-t", "en",
             "-D", "language=ja",  # otherwise Sphinx extracts the text after its translation
             "-d", f"{folder}/doctrees", str(SOURCE), f"{folder}/out"], check=True,
        )
        catalog = read_po(io.BytesIO(Path(folder, "out", "manual.pot").read_bytes()))
    found: dict[str, list[str]] = {}
    for message in catalog:
        if message.id and JAPANESE.search(message.id):
            pages = {Path(place).as_posix().split("/manual/")[-1].removeprefix("../") for place, _ in message.locations}
            found[message.id] = sorted(page.removesuffix(".md") for page in pages)
    return found


def read_english() -> dict[str, str]:
    """Read the translations: Japanese sentence to English text."""
    if not PO.exists():
        return {}
    return {m.id: m.string for m in read_po(io.BytesIO(PO.read_bytes()), locale="en") if m.id and m.string}


def render(sentences: dict[str, list[str]], english: dict[str, str]) -> bytes:
    """Write the catalog as bytes, sorted by page, without dates or line numbers, so that diffs stay small."""
    catalog = Catalog(locale="en", domain="manual", header_comment=HEADER.strip(), fuzzy=False)
    for sentence, pages in sorted(sentences.items(), key=lambda item: (item[1], item[0])):
        catalog.add(sentence, english.get(sentence, ""), locations=[(page, None) for page in pages])
    out = io.BytesIO()
    write_po(out, catalog, width=0, omit_header=True, include_lineno=False)
    header = HEADER + 'msgid ""\nmsgstr ""\n"Language: en\\n"\n"MIME-Version: 1.0\\n"\n' \
        '"Content-Type: text/plain; charset=utf-8\\n"\n"Content-Transfer-Encoding: 8bit\\n"\n\n'
    return header.encode() + out.getvalue()


def flatten(tree: dict, prefix: str = "") -> dict[str, str]:
    """Flatten a nested message file into dotted keys."""
    flat: dict[str, str] = {}
    for key, value in tree.items():
        flat.update(flatten(value, f"{prefix}{key}.") if isinstance(value, dict) else {prefix + key: str(value)})
    return flat


def screen_labels() -> dict[str, list[str]]:
    """Map each Japanese text of the app to the English texts it has on screen."""
    japanese, english = (flatten(json.loads((LOCALES / f"{x}.json").read_text(encoding="utf-8"))) for x in ("ja", "en"))
    labels: dict[str, list[str]] = defaultdict(list)
    for key, text in japanese.items():
        if english[key] not in labels[text]:
            labels[text].append(english[key])
    return labels


def area(page: str) -> str:
    """Name the work package of a page: its folder, or its two folders under how-to."""
    parts = page.split("/")
    return "-".join(parts[:2]) if parts[0] == "how-to" and len(parts) > 2 else parts[0]


def without_quoted_japanese(text: str) -> str:
    """Drop the parentheses that quote a Japanese text of the app, code, and what is kept on purpose."""
    for kept in KEPT:
        text = text.replace(kept, "")
    text = re.sub(r"`[^`]*`", "", text)
    while (shorter := re.sub(r"\([^()]*\)", "", text)) != text:
        text = shorter
    return text


def missing_labels(sentence: str, text: str, labels: dict[str, list[str]]) -> list[str]:
    """List the screen labels of a sentence whose English text on screen is not in the translation."""

    def plain(value: str) -> str:
        """Drop markup, placeholders and trailing colons, which the prose writes differently."""
        return re.sub(r"\{\w+\}|[*`:…]|\.\.\.", "", value).casefold().strip()

    text = plain(text)
    quoted = [a for a, _ in QUOTED.findall(sentence) if a in labels]
    return [label for label in quoted if not any(plain(form) in text for form in labels[label])]


def problems(
    sentences: dict[str, list[str]], english: dict[str, str], labels: dict[str, list[str]] | None = None
) -> list[str]:
    """List what is wrong with the translation. With ``labels``, compare the quoted screen labels too."""
    found = []
    for sentence, pages in sentences.items():
        text = english.get(sentence, "")
        where = pages[0]
        if not text:
            found.append(f"{where}: no English text: {sentence[:60]!r}")
        elif sentence.count("`") != text.count("`"):
            found.append(f"{where}: the number of ` differs: {text[:60]!r}")
        elif re.search(f"[［］「」。、]|{JAPANESE.pattern}", without_quoted_japanese(text)):
            found.append(f"{where}: Japanese in: {text[:60]!r}")
        elif missing := missing_labels(sentence, text, labels or {}):
            found.append(f"{where}: not the label on screen for {missing}: {text[:60]!r}")
    return found


def main(argv: list[str] | None = None) -> int:
    """Run the command line; 0 on success, 1 when the check or a fill finds problems."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--check", action="store_true")
    group.add_argument("--todo", type=Path, metavar="DIR")
    group.add_argument("--fill", type=Path, nargs="+", metavar="FILE")
    args = parser.parse_args(argv)
    sentences, english = extract(), read_english()
    if args.todo:
        labels = screen_labels()
        args.todo.mkdir(parents=True, exist_ok=True)
        packages: dict[str, list[str]] = defaultdict(list)
        for sentence, pages in sorted(sentences.items(), key=lambda item: item[1]):
            if english.get(sentence):
                continue
            quoted = {a or b for a, b in QUOTED.findall(sentence)} | {sentence}
            entry = {"ja": sentence, "page": pages[0], "labels": {q: labels[q] for q in sorted(quoted) if q in labels}}
            packages[area(pages[0])].append(json.dumps(entry, ensure_ascii=False))
        for name, lines in packages.items():
            (args.todo / f"{name}.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")
            print(f"{name}: {len(lines)}")
        return 0
    if args.fill:
        for path in args.fill:
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if not line.strip():
                    continue
                entry = json.loads(line)
                if entry["ja"] not in sentences:
                    print(f"{path}:{number}: not in the manual: {entry['ja'][:60]!r}", file=sys.stderr)
                    continue
                english[entry["ja"]] = entry["en"]
        PO.parent.mkdir(parents=True, exist_ok=True)
        PO.write_bytes(render(sentences, english))
        print(f"{sum(1 for s in sentences if english.get(s))} of {len(sentences)} sentences have English text")
        return 0
    found = problems(sentences, english, screen_labels())
    if not found and PO.read_bytes() != render(sentences, english):
        found = [f"{PO.relative_to(ROOT)} is stale; run tools/manual/translate.py --fill /dev/null"]
    for line in found[:50]:
        print(line, file=sys.stderr)
    print(f"{len(sentences)} sentences, {len(found)} problems")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
