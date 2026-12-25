---
id: TC-IMPORT-009
title: KiCad回路図の読み込まなかった要素が表示される
objective: 読み込めない要素の種類と件数が、ステータスバーに表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/import/kicad
---
# Setup
- demo-empty.mdkproj を開いている
- テキストエディターで、内容が「(kicad_sch (bus) (no_connect) (no_connect))」のファイル skipped.kicad_sch を作成している

# Test
## Step
［読み込み/書き出し］タブの［KiCad回路図...］をクリックし、skipped.kicad_sch を指定する
## Expect
ステータスバーに「読み込まなかった要素: バス 1件、未接続マーク 2件」を含むメッセージが表示される
