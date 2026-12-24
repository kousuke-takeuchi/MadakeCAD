---
id: TC-CLI-017
title: 同じ内容の図面はdraft-checkで一致する
objective: つながりが同じ場合に合格することを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-draft
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える

# Test
## Step
madake draft-check <デモ>/demo-conveyor.mdkproj を実行する
## Expect
「合っています:」で始まる行が表示される
