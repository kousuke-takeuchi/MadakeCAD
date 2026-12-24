---
id: TC-CLI-006
title: アプリが起動していない場合はエラーになる
objective: 未起動のときに理由が分かるメッセージが表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを終了している
- madake コマンドをインストールしている

# Test
## Step
madake status を実行する
## Expect
「MadakeCADアプリが起動していません」と 127.0.0.1:9310 を含むメッセージが表示される

## Step
直前のコマンドの終了コードを表示する（macOSとLinuxは echo $?、PowerShellは echo $LASTEXITCODE）
## Expect
1 が表示される
