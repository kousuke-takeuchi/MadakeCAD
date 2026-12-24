---
id: TC-CLI-023
title: 配列でないファイルはexecでエラーになる
objective: 形式の誤ったファイルでは図面が変わらないことを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/automation/cli-exec
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- madakecad-demo フォルダに、内容が {} だけの cli-bad.json がある

# Test
## Step
madake exec <デモ>/cli-bad.json を実行する
## Expect
「Commandの配列」を含むエラーが表示され、図面は変わらない
