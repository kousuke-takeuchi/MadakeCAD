---
id: TC-CLI-018
title: 一部だけの下書きはdraft-checkで不一致になる
objective: 不足があると内容を表示して終了コード1になることを確認する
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
madake draft-check <デモ>/demo-conveyor.mdkproj を実行する
## Expect
「合っていません:」と「どのシートにも無いピン:」が表示される

## Step
直前のコマンドの終了コードを表示する（macOSとLinuxは echo $?、PowerShellは echo $LASTEXITCODE）
## Expect
1 が表示される
