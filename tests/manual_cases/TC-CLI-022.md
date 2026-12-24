---
id: TC-CLI-022
title: undoとredoで編集を戻してやり直せる
objective: コマンドから履歴を操作できることを確認する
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
BT2 が追加される

## Step
madake undo を実行する
## Expect
「元に戻しました」と表示され、BT2 が図面から削除される

## Step
madake redo を実行する
## Expect
「やり直しました」と表示され、BT2 が再び表示される
