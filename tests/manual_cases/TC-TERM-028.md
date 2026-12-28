---
id: TC-TERM-028
title: 内部側にする向きを変更できる
objective: 内部側の指定が表と図面に反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/swap-sides
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(8極) TB1 を配置し、端子2と端子5にジャンパを掛けている
- 端子台エディタで TB1 を表示している

# Test
## Step
［内部側］をクリックし、［右側］を選択して、［適用］をクリックする
## Expect
端子台エディタを閉じると、ジャンパの線が端子台の右側に表示される

## Step
Ctrl+Z（macOSは Cmd+Z）を押す
## Expect
ジャンパの線が左側に戻る
