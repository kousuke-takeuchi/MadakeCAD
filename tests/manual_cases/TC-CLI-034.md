---
id: TC-CLI-034
title: statusで保存先と未保存の変更の有無が表示される
objective: madake status が保存先のファイルと未保存の変更の有無を表示することを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj のコピーを開いている
- madake コマンドをインストールしている

# Test
## Step
ターミナルで madake status を実行する
## Expect
ファイルに開いたファイルの場所、未保存の変更に「なし」が表示される

## Step
画面でシンボルを1つ削除し、madake status を実行する
## Expect
未保存の変更に「あり」が表示される
