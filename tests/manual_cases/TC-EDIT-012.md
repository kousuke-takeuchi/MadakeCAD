---
id: TC-EDIT-012
title: 非表示の要素は選択されない
objective: クリックとすべて選択の対象外になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/view-classes
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［表示］タブの［シンボル］をクリックする
## Expect
シンボルが非表示になる

## Step
L1 があった位置をクリックする
## Expect
L1 は選択されない

## Step
`Ctrl+A`（macOSは `Cmd+A`）を使い、`Delete` キーを使ってから［シンボル］をクリックする
## Expect
配線などの表示中の要素は削除され、シンボルは削除されずに残っている
