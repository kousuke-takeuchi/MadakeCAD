---
id: TC-CLI-021
title: execでコマンドを実行できる
objective: JSONファイルの編集が図面に反映されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-exec
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- demo-commands.json の sheet_id が 制御回路 シートのIDになっていて、直流電源 BT2 を1つ追加する内容である
- 制御回路 シートに BT2 がない

# Test
## Step
madake exec <デモ>/demo-commands.json を実行する
## Expect
「1 件のコマンドを実行しました」と表示され、制御回路シートに BT2 が追加される
