---
id: TC-SYM-007
title: ブロックを移動、回転すると配線が追従する
objective: 配置後の接続の維持を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/blocks
---
# Setup
- demo-empty.mdkproj を開いている
- ブロックを1つ配置し、ピンに配線を接続している

# Test
## Step
ブロックをドラッグして移動する
## Expect
配線がピンに追従する

## Step
ブロックを選択して `R` キーを使う
## Expect
ブロックが回転し、配線は接続したままになる
