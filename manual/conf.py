"""Sphinx configuration for the MadakeCAD user manual."""

import json
import os
import re
import sys

sys.path.insert(0, os.path.abspath("../tools/manual"))

# -- Project ------------------------------------------------------------
# project はフォルダ名と ZIP 名に使う。英数字と . _ - だけにする。
project = "madakecad"
# en タグがあるときは英語版（tools/manual/build.py が付ける）。原文は日本語で、訳は locales/en にある。
english = tags.has("en")  # noqa: F821
html_title = "MadakeCAD User Manual" if english else "MadakeCAD 取扱説明書"

# release はアプリの版（package.json の version）と同じにする。
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "package.json"), encoding="utf-8") as _f:
    release = str(json.load(_f)["version"])

# -- Language -----------------------------------------------------------
language = "en" if english else "ja"
locale_dirs = ["locales/"]
# 全ページの訳を1つのファイル（locales/en/LC_MESSAGES/manual.po）にまとめる。同じ文は1回だけ訳す。
gettext_compact = "manual"
gettext_additional_targets = ["literal-block"]
# 英語の画面写真は _images/en/。無い画像は日本語のものを使う。
figure_language_filename = "{path}{language}/{basename}{ext}"

# -- Extensions ---------------------------------------------------------
extensions = [
    "myst_parser",
    "sphinx_design",
    "testcases",
]
myst_enable_extensions = ["colon_fence"]

# -- HTML ---------------------------------------------------------------
html_theme = "furo"
html_static_path = ["_static"]
html_css_files = ["manual.css"]
html_js_files = ["zoom.js"]
html_search_options = {"type": "ja_bigram.BigramSplitter"}
html_show_copyright = False
# 原稿は日本語なので、英語版には原稿へのリンクを付けない。
html_copy_source = not english

exclude_patterns = ["shots", "samples", "_build", "build", "dist", "locales", ".venv", "requirements*.txt"]

# -- Test kit -----------------------------------------------------------
# MadakeCAD はデスクトップアプリ（macOS、Windows、Linux）。
testcases_dir = "../tests/manual_cases"
testcases_platforms = ["macos", "windows", "linux"]
testcases_platform_labels = {"macos": "macOS", "windows": "Windows", "linux": "Linux"}

# 説明のページの最後のテストケース一覧は、testkit 版だけテスト実施画面へリンクする。
testcases_links = tags.has("testkit")  # noqa: F821

# testkit タグがないとき（利用者向けの manual 版）はテスト画面を出力しない
if not tags.has("testkit"):  # noqa: F821  (tags は Sphinx が conf.py に渡す)
    exclude_patterns.append("testkit.md")


_CASE_SECTION = re.compile(r"^(?:## テストケース\n+)?```\{testcase-links\}[^`]*```\n?", re.M)


def _english_source(app, docname, source):
    """英語版では、日本語だけのテストケースの一覧を省き、英語の見本ファイルを使う。"""
    source[0] = _CASE_SECTION.sub("", source[0]).replace("</samples/", "</samples/en/")


def setup(app):
    if english:
        app.connect("source-read", _english_source)
