"""Load and validate manual test case files (tmt-style Markdown + YAML front matter).

This module has no Sphinx dependency so it can be tested on its own.
"""

from __future__ import annotations

import re
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

import yaml

PRIORITIES = ("high", "medium", "low")
REQUIRED_KEYS = ("id", "title", "objective", "priority", "platforms")

_FRONT_MATTER = re.compile(r"\A---\n(.*?)\n---\n?(.*)\Z", re.S)
_HEADING = re.compile(r"^(#{1,2})\s+(.+?)\s*$")


class CaseFormatError(ValueError):
    """A test case file does not follow the required format."""

    def __init__(self, path: Path, message: str) -> None:
        super().__init__(f"{path}: {message}")
        self.path = path


@dataclass(frozen=True)
class Step:
    action: str
    expect: str


@dataclass(frozen=True)
class Case:
    id: str
    title: str
    objective: str
    priority: str
    platforms: tuple[str, ...]
    howto: str | None
    setup: str
    steps: tuple[Step, ...]
    source: Path


def parse_case(path: Path, platforms: Sequence[str]) -> Case:
    try:
        text = path.read_text(encoding="utf-8-sig").replace("\r\n", "\n")
    except UnicodeDecodeError as exc:
        raise CaseFormatError(path, "UTF-8 で保存してください（文字コードを読み取れません）") from exc
    match = _FRONT_MATTER.match(text)
    if not match:
        raise CaseFormatError(path, "先頭に front matter（--- で囲んだ YAML）がありません")
    try:
        meta = yaml.safe_load(match.group(1)) or {}
    except yaml.YAMLError as exc:
        raise CaseFormatError(path, f"front matter の YAML が不正です: {exc}") from exc
    if not isinstance(meta, dict):
        raise CaseFormatError(path, "front matter の YAML はキーと値の組で書いてください")

    for key in REQUIRED_KEYS:
        if meta.get(key) in (None, "", []):
            raise CaseFormatError(path, f"必須項目 {key} がありません")

    case_id = str(meta["id"])
    if case_id != path.stem:
        raise CaseFormatError(path, f"id（{case_id}）とファイル名（{path.stem}）が一致しません")

    priority = str(meta["priority"])
    if priority not in PRIORITIES:
        raise CaseFormatError(path, f"priority は {', '.join(PRIORITIES)} のどれかにしてください: {priority}")

    raw_platforms = meta["platforms"]
    if not isinstance(raw_platforms, list):
        raise CaseFormatError(path, "platforms はリスト（例: [windows, macos]）で書いてください")
    for p in raw_platforms:
        if str(p) not in platforms:
            raise CaseFormatError(path, f"未知の platform です: {p}（使える値: {', '.join(platforms)}）")

    howto = meta.get("howto")
    if howto is not None and not isinstance(howto, str):
        raise CaseFormatError(path, "howto は docname の文字列で書いてください")

    setup, steps = _parse_body(path, match.group(2))
    return Case(
        id=case_id,
        title=str(meta["title"]),
        objective=str(meta["objective"]),
        priority=priority,
        platforms=tuple(str(p) for p in raw_platforms),
        howto=howto.strip().lstrip("/").removesuffix(".md") if howto else None,
        setup=setup,
        steps=steps,
        source=path,
    )


def _parse_body(path: Path, body: str) -> tuple[str, tuple[Step, ...]]:
    section: str | None = None  # "setup" | "test"
    current: str | None = None  # "setup" | "step" | "expect"
    buffers: dict[str, list[str]] = {"setup": []}
    pairs: list[list[str]] = []  # [action, expect]
    step_lines: list[str] = []
    expect_lines: list[str] = []
    seen_test = False

    def flush() -> None:
        nonlocal step_lines, expect_lines
        if current == "step":
            pairs.append(["\n".join(step_lines).strip(), None])  # type: ignore[list-item]
            step_lines = []
        elif current == "expect":
            pairs[-1][1] = "\n".join(expect_lines).strip()
            expect_lines = []

    for line in body.split("\n"):
        m = _HEADING.match(line)
        if m:
            level, name = len(m.group(1)), m.group(2).strip().lower()
            if level == 1 and name == "setup":
                flush()
                section, current = "setup", "setup"
                continue
            if level == 1 and name == "test":
                flush()
                section, current, seen_test = "test", None, True
                continue
            if level == 2 and section == "test" and name == "step":
                if current == "step":
                    raise CaseFormatError(path, "## Step の後に ## Expect がありません")
                flush()
                current = "step"
                continue
            if level == 2 and section == "test" and name == "expect":
                if current != "step":
                    raise CaseFormatError(path, "## Expect の前に ## Step がありません")
                flush()
                current = "expect"
                continue
            raise CaseFormatError(path, f"使えない見出しです: {line.strip()}")
        if current == "setup":
            buffers["setup"].append(line)
        elif current == "step":
            step_lines.append(line)
        elif current == "expect":
            expect_lines.append(line)
        elif line.strip():
            raise CaseFormatError(path, f"見出しの外に本文があります: {line.strip()}")

    if current == "step":
        raise CaseFormatError(path, "最後の ## Step の後に ## Expect がありません")
    flush()

    if not seen_test:
        raise CaseFormatError(path, "# Test の見出しがありません")
    if not pairs:
        raise CaseFormatError(path, "# Test の下に ## Step と ## Expect の組が 1 組もありません")
    for i, (action, expect) in enumerate(pairs, start=1):
        if not action or not expect:
            raise CaseFormatError(path, f"{i} 番目の Step または Expect が空です")
    setup = "\n".join(buffers["setup"]).strip()
    return setup, tuple(Step(a, e) for a, e in pairs)


def load_cases(directory: Path, platforms: Sequence[str]) -> list[Case]:
    if not directory.is_dir():
        raise CaseFormatError(directory, "テストケースのフォルダがありません")
    cases = [parse_case(p, platforms) for p in sorted(directory.glob("*.md")) if not p.name.startswith(".")]
    return sorted(cases, key=lambda c: c.id)
