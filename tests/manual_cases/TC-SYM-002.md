---
id: TC-SYM-002
title: 配置した後に向きを変更すると配線が追従する
objective: 配置後の回転と反転を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/place
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
L1 を選択し、`R` キーを使う
## Expect
L1 が90度回転し、配線は回転後の端子に接続している

## Step
`Y` キーを使う
## Expect
L1 が上下に反転し、配線は接続したままになる
