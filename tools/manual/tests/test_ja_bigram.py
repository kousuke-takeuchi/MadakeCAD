import json
import shutil
import subprocess
from pathlib import Path

import pytest

from ja_bigram import BigramSplitter


def split(text):
    return BigramSplitter({}).split(text)


def test_kanji_run_becomes_bigrams():
    assert split("設定画面") == ["設定", "定画", "画面"]


def test_mixed_scripts():
    assert split("CSVを出力") == ["CSV", "を出", "出力"]


def test_latin_words_and_spaces():
    assert split("Windows 版 setup") == ["Windows", "版", "setup"]


def test_katakana_with_long_vowel():
    assert split("エクスポート") == ["エク", "クス", "スポ", "ポー", "ート"]


def test_punctuation_splits_runs():
    assert split("保存、終了") == ["保存", "終了"]


def test_middle_dot_separates():
    assert split("データ・ベース") == ["デー", "ータ", "ベー", "ース"]


def test_nfd_dakuten_is_folded():
    assert split("テ\u3099ータ") == split("データ") == ["デー", "ータ"]


def test_iteration_mark():
    assert split("人々") == ["人々"]


def test_emoji_is_separator():
    assert split("保存✅") == ["保存"]


def test_halfwidth_kana():
    assert split("ｶﾀｶﾅ") == ["カタ", "タカ", "カナ"]


CORPUS = [
    "データ・ベース", "テ\u3099ータ", "人々", "保存✅", "ｶﾀｶﾅ", "設定画面",
    "CSVを出力", "Windows 版 setup", "エクスポート", "保存、終了",
    "第3章の説明", "Type-C", "Cドライブ", "X軸", "版 の 違い", "漢字abc漢字", "foo_bar 12",
]


def test_js_matches_python():
    node = shutil.which("node")
    if node is None:
        pytest.skip("node not available")
    js = Path(__file__).resolve().parents[1] / "testkit_static" / "ja-search.js"
    script = (
        "const fs=require('fs');eval(fs.readFileSync(process.argv[1],'utf8')+';globalThis.sq=splitQuery');"
        "console.log(JSON.stringify(JSON.parse(process.argv[2]).map(q=>sq(q))))"
    )
    out = subprocess.run(
        [node, "-e", script, str(js), json.dumps(CORPUS)],
        capture_output=True, text=True, check=True,
    ).stdout
    expected = [[t for t in split(q) if len(t) > 1] for q in CORPUS]
    assert json.loads(out) == expected
