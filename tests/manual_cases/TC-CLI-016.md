---
id: TC-CLI-016
title: draftで機能シートを下書きできる
objective: 元の図面から新しいシートが作成され、1回で元に戻ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-draft
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- シードが作成した demo-draft.json（name が 電源まわり、columns が BT1 と F1、PB2、source_path が demo-conveyor.mdkproj）を使う
- 開いているプロジェクトに保存していない変更がない

# Test
## Step
madake open <デモ>/demo-empty.mdkproj を実行する
## Expect
シートが1枚のプロジェクトが表示される

## Step
madake draft <デモ>/demo-draft.json を実行する
## Expect
「機能シートを作りました」と表示され、アプリにシート「電源まわり」が追加される

## Step
madake undo を実行する
## Expect
シート「電源まわり」が削除される
