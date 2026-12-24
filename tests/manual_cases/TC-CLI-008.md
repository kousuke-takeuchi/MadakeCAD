---
id: TC-CLI-008
title: saveでプロジェクトを保存できる
objective: 開いているプロジェクトが指定した場所に保存されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-files
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- madakecad-demo フォルダに cli-save.mdkproj がない

# Test
## Step
madake save <デモ>/cli-save.mdkproj を実行する
## Expect
「保存しました:」と保存先が表示され、cli-save.mdkproj が作成される
