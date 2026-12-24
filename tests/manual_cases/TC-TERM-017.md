---
id: TC-TERM-017
title: 端子台エディターからチャートと接続図を書き出せる
objective: 端子台エディターで表示している端子台の帳票が書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/export-chart
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
［チャートを生成］をクリックし、表示された保存先のまま保存する
## Expect
X1-terminal-chart.csv が作成され、ステータスバーに行数と保存先が表示される

## Step
［端子接続図を生成］をクリックし、表示されたファイル名で保存する
## Expect
X1-terminal-diagram.pdf が作成され、ステータスバーにページ数と保存先が表示される
