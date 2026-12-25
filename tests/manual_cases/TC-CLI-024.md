---
id: TC-CLI-024
title: 相対パスは、コマンドを実行したフォルダから解釈される
objective: save、export、openの相対パスがターミナルのフォルダを基準にすることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-files
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- ターミナルで madakecad-demo フォルダに移動している
- madakecad-demo フォルダに cli-relative.mdkproj と cli-relative.csv がない

# Test
## Step
madake save cli-relative.mdkproj を実行する
## Expect
「保存しました:」と保存先の絶対パスが表示され、madakecad-demo フォルダに cli-relative.mdkproj が作成される

## Step
madake export bom cli-relative.csv を実行する
## Expect
madakecad-demo フォルダに cli-relative.csv が作成される

## Step
madake open cli-relative.mdkproj を実行する
## Expect
「読み込みました:」と表示され、アプリの画面に3シートが表示される
