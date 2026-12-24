---
id: TC-IMPORT-002
title: KiCad回路図でないファイルは読み込まれない
objective: 読み込みに失敗した場合に表示中のプロジェクトが変わらないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/import/kicad
---
# Setup
- demo-conveyor.mdkproj を開いている
- テキストエディターで、内容が「(test)」のファイル broken.kicad_sch を作成している

# Test
## Step
［読み込み/書き出し］タブの［読み込み］にある［KiCad回路図...］をクリックし、broken.kicad_sch を指定する
## Expect
ステータスバーに「OPEN」で始まるメッセージが表示され、demo-conveyor.mdkproj が表示されたままになる
