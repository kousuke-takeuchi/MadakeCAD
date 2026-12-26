---
id: TC-CLI-035
title: KiCadとDXFの拡張子には保存できない
objective: 読み込み元のファイルが、プロジェクトの内容で上書きされないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-files
---
# Setup
- MadakeCADを起動している
- madake コマンドをインストールしている
- ターミナルで madakecad-demo フォルダに移動している

# Test
## Step
madake open demo-import.kicad_sch を実行し、続けて madake save demo-import.kicad_sch を実行する
## Expect
保存できないことと、拡張子を .mdkproj にすることを案内するエラーが表示され、demo-import.kicad_sch の更新日時は変わらない

## Step
madake save imported.mdkproj を実行する
## Expect
「保存しました:」と保存先が表示され、アプリのタイトルが「MadakeCAD - [imported.mdkproj]」になる
