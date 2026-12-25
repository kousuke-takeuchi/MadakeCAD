---
id: TC-EDIT-003
title: 矢印キーでグリッド1つ分移動する
objective: 矢印キーでの移動量と配線の追従を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- L1 を選択している

# Test
## Step
`→` キーを1回使う
## Expect
L1 が2.5 mm右に移動し、配線が追従する

## Step
`Esc` キーで選択を解除し、`→` キーを使う
## Expect
どの要素も移動しない
