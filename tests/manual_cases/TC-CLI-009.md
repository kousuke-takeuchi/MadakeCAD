---
id: TC-CLI-009
title: openでプロジェクトを開ける
objective: 指定したプロジェクトがアプリに表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-files
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- 開いているプロジェクトに保存していない変更がない

# Test
## Step
madake open <デモ>/demo-empty.mdkproj を実行する
## Expect
「読み込みました:」と表示され、アプリの画面のシートが1枚になる

## Step
madake open <デモ>/demo-conveyor.mdkproj を実行する
## Expect
アプリの画面に 制御回路、入出力、盤レイアウト の3シートが表示される
