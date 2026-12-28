---
id: TC-SHEET-016
title: 回路テンプレートを追加して元に戻せる
objective: テンプレートの回路が1回の操作で取り消せることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/templates
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［プロジェクト］タブの［回路テンプレート］をクリックする
## Expect
［テンプレートから開始］の画面に［24V制御基本］［モータ起動回路］［非常停止回路］が表示される

## Step
［非常停止回路］を選択する
## Expect
プレビューのES1が、きのこ形の非常停止のシンボルで表示される

## Step
［24V制御基本］を選択し、［このテンプレートで開始］をクリックする
## Expect
シートに部品と配線が追加される

## Step
［元に戻す］をクリックする
## Expect
追加した部品と配線がすべてなくなる
