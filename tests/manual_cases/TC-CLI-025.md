---
id: TC-CLI-025
title: pdf-bookは既定ですべての帳票を付ける
objective: --reports を省いた場合と none を指定した場合のページを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-export
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える

# Test
## Step
madake export pdf-book <デモ>/book-all.pdf を実行する
## Expect
book-all.pdf の表紙と回路図の後ろに、電線リストや部品表などの帳票のページが付いている

## Step
madake export pdf-book <デモ>/book-none.pdf --reports none を実行する
## Expect
book-none.pdf は表紙と回路図だけで、帳票のページがない
