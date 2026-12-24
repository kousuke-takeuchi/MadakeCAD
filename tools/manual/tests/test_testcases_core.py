from pathlib import Path

import pytest

from testcases_core import CaseFormatError, Step, load_cases, parse_case

PLATFORMS = ["windows", "macos", "android", "web"]

VALID = """\
---
id: TC-EXPORT-001
title: CSV をエクスポートできる
objective: 一覧データを CSV に書き出せることを確認する
priority: high
platforms: [windows, macos]
howto: how-to/export
---
# Setup
- サンプルデータを 10 件登録してある

# Test
## Step
CSV を書き出す
## Expect
保存先に 10 行の CSV ができる

## Step
CSV を表計算ソフトで開く
## Expect
文字化けしない
"""


def write(tmp_path: Path, name: str, text: str, encoding: str = "utf-8") -> Path:
    p = tmp_path / name
    p.write_bytes(text.encode(encoding))
    return p


def test_parse_valid_case(tmp_path):
    case = parse_case(write(tmp_path, "TC-EXPORT-001.md", VALID), PLATFORMS)
    assert case.id == "TC-EXPORT-001"
    assert case.title == "CSV をエクスポートできる"
    assert case.objective == "一覧データを CSV に書き出せることを確認する"
    assert case.priority == "high"
    assert case.platforms == ("windows", "macos")
    assert case.howto == "how-to/export"
    assert case.setup == "- サンプルデータを 10 件登録してある"
    assert case.steps == (
        Step("CSV を書き出す", "保存先に 10 行の CSV ができる"),
        Step("CSV を表計算ソフトで開く", "文字化けしない"),
    )


def test_bom_and_crlf_are_accepted(tmp_path):
    text = "﻿" + VALID.replace("\n", "\r\n")
    case = parse_case(write(tmp_path, "TC-EXPORT-001.md", text), PLATFORMS)
    assert case.id == "TC-EXPORT-001"
    assert case.steps[0] == Step("CSV を書き出す", "保存先に 10 行の CSV ができる")


def test_howto_and_setup_are_optional(tmp_path):
    text = VALID.replace("howto: how-to/export\n", "").replace(
        "# Setup\n- サンプルデータを 10 件登録してある\n\n", ""
    )
    case = parse_case(write(tmp_path, "TC-EXPORT-001.md", text), PLATFORMS)
    assert case.howto is None
    assert case.setup == ""


def expect_error(tmp_path, text, fragment, name="TC-EXPORT-001.md"):
    path = write(tmp_path, name, text)
    with pytest.raises(CaseFormatError) as exc:
        parse_case(path, PLATFORMS)
    assert name in str(exc.value)
    assert fragment in str(exc.value)


def test_non_utf8_file(tmp_path):
    path = write(tmp_path, "TC-EXPORT-001.md", VALID, encoding="cp932")
    with pytest.raises(CaseFormatError) as exc:
        parse_case(path, PLATFORMS)
    assert "TC-EXPORT-001.md" in str(exc.value)
    assert "UTF-8" in str(exc.value)


def test_missing_front_matter(tmp_path):
    expect_error(tmp_path, "# Test\n## Step\na\n## Expect\nb\n", "front matter")


def test_invalid_yaml(tmp_path):
    expect_error(tmp_path, VALID.replace("priority: high", "priority: [high"), "YAML")


@pytest.mark.parametrize("key", ["id", "title", "objective", "priority", "platforms"])
def test_missing_required_key(tmp_path, key):
    lines = [l for l in VALID.splitlines(keepends=True) if not l.startswith(f"{key}:")]
    expect_error(tmp_path, "".join(lines), key)


def test_id_must_match_filename(tmp_path):
    expect_error(tmp_path, VALID, "ファイル名", name="TC-OTHER-001.md")


def test_bad_priority(tmp_path):
    expect_error(tmp_path, VALID.replace("priority: high", "priority: urgent"), "priority")


def test_unknown_platform(tmp_path):
    expect_error(tmp_path, VALID.replace("[windows, macos]", "[windows, ios]"), "ios")


def test_platforms_must_be_list(tmp_path):
    expect_error(tmp_path, VALID.replace("[windows, macos]", "windows"), "platforms")


def test_step_without_expect(tmp_path):
    text = VALID.replace("## Expect\n文字化けしない\n", "")
    expect_error(tmp_path, text, "Expect")


def test_expect_without_step(tmp_path):
    text = VALID.replace("## Step\nCSV を書き出す\n", "")
    expect_error(tmp_path, text, "Step")


def test_empty_step_text(tmp_path):
    expect_error(tmp_path, VALID.replace("CSV を書き出す\n", ""), "空")


def test_no_test_section(tmp_path):
    head = VALID.split("# Test")[0]
    expect_error(tmp_path, head, "# Test")


def test_unknown_heading(tmp_path):
    expect_error(tmp_path, VALID + "\n# Notes\nmemo\n", "Notes")


def test_deeper_headings_are_content(tmp_path):
    text = VALID.replace("CSV を書き出す\n", "CSV を書き出す\n### 補足\n上書きする\n")
    case = parse_case(write(tmp_path, "TC-EXPORT-001.md", text), PLATFORMS)
    assert case.steps[0].action == "CSV を書き出す\n### 補足\n上書きする"


def test_load_cases_sorts_and_ignores_other_files(tmp_path):
    write(tmp_path, "TC-EXPORT-001.md", VALID)
    write(tmp_path, "TC-A-001.md", VALID.replace("TC-EXPORT-001", "TC-A-001"))
    write(tmp_path, "notes.txt", "not a case")
    cases = load_cases(tmp_path, PLATFORMS)
    assert [c.id for c in cases] == ["TC-A-001", "TC-EXPORT-001"]


def test_load_cases_missing_directory(tmp_path):
    with pytest.raises(CaseFormatError):
        load_cases(tmp_path / "nope", PLATFORMS)


def test_appledouble_files_are_skipped(tmp_path):
    (tmp_path / "._TC-A-001.md").write_bytes(b"\x00\x05\x16\x07 binary")
    assert load_cases(tmp_path, ["windows"]) == []
