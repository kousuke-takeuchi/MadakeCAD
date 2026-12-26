---
id: TC-TERM-012
title: 端子台を2段に変更できる
objective: 段数の変更で段の記号とLv列が表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/multi-level
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディタが開き、X1の端子1から6の行が表示される

## Step
［多段生成］をクリックし、［段数］を「2」にして［適用］をクリックする
## Expect
端子番号に a、b が付き、［Lv］列が表示される

## Step
端子台エディタを開いたまま `Ctrl+Z`（macOSは `Cmd+Z`）キーを押す
## Expect
端子番号から a、b がなくなり、［Lv］列が非表示になる
