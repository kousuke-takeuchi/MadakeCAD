---
id: TC-EDIT-008
title: Shift+F で選択した要素を表示する
objective: 選択範囲の表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
L1 を選択し、`Shift+F` キーを使う
## Expect
L1 が画面の中央に拡大して表示される

## Step
`Esc` キーで選択を解除し、`Shift+F` キーを使う
## Expect
シート上のすべての要素が画面に収まる
