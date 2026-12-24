---
id: TC-TERM-014
title: 部品DBの端子台の型番を割り当てられる
objective: 割り当てた型番が部品表に反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/assign-part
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
［部品割当］をクリックし、「DEMO-TB-6P」を検索して選択し、［割当］をクリックする
## Expect
画面が閉じ、ステータスバーに型番 DEMO-TB-6P を割り当てたことが表示される

## Step
［レポート］タブの［部品表 (BOM)］でCSVを書き出して開く
## Expect
DEMO-TB-6P の行に X1 が出力されている
