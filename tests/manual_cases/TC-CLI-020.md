---
id: TC-CLI-020
title: renumberで線番を振り直せる
objective: 開始番号を指定して振り直せることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake renumber --mode renumber --start 101 を実行する
## Expect
「線番を採番しました」と表示され、画面の数字の線番が101以降になる。2枚のシートにつながる P24 と N24 の配線にも、101以降の番号が付く。「変更した既存の線番」の行に、前後の線番が表示される

## Step
madake undo を実行する
## Expect
線番が実行前の番号に戻る
