---
id: TC-TERM-011
title: 極数の上限を超える予備端子は追加できない
objective: 上限を超える個数では適用できないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/add-spare-terminals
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
［予備挿入］をクリックし、［個数:］に「45」を入力する
## Expect
「極数の上限を超えます (上限50極)」と表示され、［適用］が無効になる
