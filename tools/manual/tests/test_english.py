"""Tests for the tools of the English manual: translate.py, english_samples.py and the English shot list."""

import json
import re
from pathlib import Path

import pytest

import english_samples
import manual_shots as ms
import translate

ROOT = Path(__file__).resolve().parents[3]
IMAGES = ROOT / "manual" / "_images"


def shot(**fields):
    return ms.Shot(**{"id": "a", "url": "/", "role": "none", "viewport": None, **fields})


def test_every_picture_has_an_english_one():
    japanese = {p.name for p in IMAGES.glob("*.png")}
    assert japanese == {p.name for p in (IMAGES / "en").glob("*.png")}
    assert [name for name in japanese if (IMAGES / name).read_bytes() == (IMAGES / "en" / name).read_bytes()] == []


def test_english_shot_list_covers_every_shot():
    settings, shots = ms.load_shots(ROOT / "manual" / "shots.yaml")
    english, translated = ms.in_english(settings, shots, ms.english_texts(ROOT))
    assert [s.id for s in translated] == [s.id for s in shots]
    assert english.app_settings == {"language": "en"}
    assert english.images_dir == settings.images_dir / "en"


def test_in_english_translates_names_and_refuses_an_unknown_text():
    settings = ms.Settings()
    texts = {"保存": ["Save"], "線色": ["Color", "Wire color"]}
    step = ms.Step("click", {"role": "button", "name": "保存"})
    _, [one] = ms.in_english(settings, [shot(steps=[step])], texts)
    assert one.steps[0].locator == {"role": "button", "name": "Save"}
    _, [both] = ms.in_english(settings, [shot(steps=[ms.Step("click", {"text": "線色"})])], texts)
    pattern = both.steps[0].locator["text"]
    assert pattern.search(" Wire color ") and not pattern.search("Wire colors")
    _, [part] = ms.in_english(settings, [shot(steps=[ms.Step("click", {"css": "tr", "has_text": "線色"})])], texts)
    assert part.steps[0].locator["has_text"].search("The Wire color row")
    with pytest.raises(ms.ShotFormatError, match="no English text"):
        ms.in_english(settings, [shot(steps=[ms.Step("click", {"text": "削除"})])], texts)


@pytest.mark.parametrize(
    ("japanese", "english", "problem"),
    [
        ("［保存］をクリックします。", "Click **Save**.", None),
        ("［保存］をクリックします。", "", "no English text"),
        ("`Esc` で閉じます。", "Close it with Esc.", "number of `"),
        ("［保存］をクリックします。", "Click ［Save］.", "Japanese in"),
        ("接点がありません", "There is no contact (接点「{値}」がありません (例: 2NO))", None),
        ("起動していません。", "起動していません。", "Japanese in"),
        ("図面を保存します", "図面 save", "Japanese in"),
        ("［日本語］", "**日本語**", None),
        ("［保存］をクリックします。", "Click **Delete**.", "not the label on screen"),
    ],
)
def test_problems_of_a_translation(japanese, english, problem):
    found = translate.problems({japanese: ["page"]}, {japanese: english}, {"保存": ["Save", "Save file"]})
    assert (len(found) == 1 and problem in found[0]) if problem else found == []


def test_catalog_is_stable_and_drops_sentences_that_left_the_manual():
    sentences = {"い": ["b"], "あ": ["a", "b"]}
    text = translate.render(sentences, {"あ": "A", "い": "B", "う": "gone"}).decode()
    assert text == translate.render(dict(reversed(sentences.items())), {"い": "B", "あ": "A"}).decode()
    assert re.findall(r'^msgid "(.+)"$', text, re.M) == ["あ", "い"]


def test_english_samples_are_up_to_date():
    assert english_samples.main(["--check"]) == 0


def test_english_samples_report_a_missing_word_and_a_stale_copy(tmp_path, monkeypatch, capsys):
    (tmp_path / "en").mkdir()
    (tmp_path / "en" / "strings.json").write_text('{"主回路": "Main Circuit"}', encoding="utf-8")
    (tmp_path / "a.mdkproj").write_text('{"name": "主回路"}', encoding="utf-8")
    (tmp_path / "t.csv").write_text("信号名\n主回路\n", encoding="utf-8")
    monkeypatch.setattr(english_samples, "SAMPLES", tmp_path)
    assert english_samples.main(["--check"]) == 1
    assert "stale: samples/en/a.mdkproj" in capsys.readouterr().err
    assert english_samples.main([]) == 0
    assert json.loads((tmp_path / "en" / "a.mdkproj").read_text(encoding="utf-8")) == {"name": "Main Circuit"}
    assert (tmp_path / "en" / "t.csv").read_text(encoding="utf-8") == "信号名\nMain Circuit\n"
    (tmp_path / "a.mdkproj").write_text('{"name": "制御回路"}', encoding="utf-8")
    assert english_samples.main([]) == 1
    assert "no English text in strings.json: 制御回路" in capsys.readouterr().err
