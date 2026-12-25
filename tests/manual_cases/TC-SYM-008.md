---
id: TC-SYM-008
title: 配線済みのピンを削除すると接続が外れる
objective: ピン表の変更時の動作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/symbols/blocks
---
# Setup
- demo-empty.mdkproj を開いている
- ブロックを1つ配置し、ピンに配線を接続している

# Test
## Step
ブロックを選択して［ピン表を編集…］をクリックし、配線済みのピンを削除して［適用］をクリックする
## Expect
ブロックの形が更新され、配線は元の位置に残って接続が外れる
