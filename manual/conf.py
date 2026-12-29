"""Sphinx configuration for the MadakeCAD user manual."""

import json
import os
import sys

sys.path.insert(0, os.path.abspath("../tools/manual"))

# -- Project ------------------------------------------------------------
# project はフォルダ名と ZIP 名に使う。英数字と . _ - だけにする。
project = "madakecad"
html_title = "MadakeCAD 取扱説明書"

# release はアプリの版（package.json の version）と同じにする。
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "package.json"), encoding="utf-8") as _f:
    release = str(json.load(_f)["version"])

# -- Language -----------------------------------------------------------
language = "ja"
locale_dirs = ["locales/"]
gettext_compact = False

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

exclude_patterns = ["_build", "build", "dist", "locales", ".venv", "requirements*.txt"]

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
