---
id: TC-TERM-008
title: 番号が重複する指定は適用できない
objective: 端子番号が重複する条件では適用できないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/renumber-terminals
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
［自動採番］をクリックし、［増分］に「0」を入力する
## Expect
端子番号が重複するという内容の表示が出て、［適用］が無効になる
