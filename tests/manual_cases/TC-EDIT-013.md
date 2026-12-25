---
id: TC-EDIT-013
title: 選択中の種類を非表示にすると選択が解除される
objective: 非表示の要素が削除されないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/view-classes
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- L1 を選択している

# Test
## Step
［表示］タブの［シンボル］をクリックし、`Delete` キーを使う
## Expect
L1 の選択が解除され、何も削除されない

## Step
［シンボル］をもう一度クリックする
## Expect
L1 が表示される
