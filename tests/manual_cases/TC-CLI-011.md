---
id: TC-CLI-011
title: 帳票と図面一式PDFを書き出せる
objective: 帳票のCSVと一括PDFが作成されることを確認する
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
madake export bom <デモ>/cli-bom.csv を実行する
## Expect
「部品表(BOM) をCSVで書き出しました:」と行数が表示される

## Step
madake export pdf-book <デモ>/cli-book.pdf --reports wire-list,bom を実行する
## Expect
「図面一式PDF を書き出しました:」とページ数が表示され、cli-book.pdf が作成される
