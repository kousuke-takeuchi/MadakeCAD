---
id: TC-CLI-010
title: シートをSVGとPDFに書き出せる
objective: exportで図面ファイルが作成されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-export
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える

# Test
## Step
madake export svg <デモ>/cli.svg を実行する
## Expect
「SVG を書き出しました:」と表示され、cli.svg が作成される

## Step
madake export pdf <デモ>/cli.pdf を実行する
## Expect
「PDF を書き出しました:」と表示され、cli.pdf に制御回路シートが描かれている
