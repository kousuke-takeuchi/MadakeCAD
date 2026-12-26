---
id: TC-WIRE-020
title: 2つの線番があるネットでは、表示されている線番だけを変更する
objective: 1つの線番を変更しても、同じネットのもう一方の線番が残ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- 離れた2本の配線を引き、線番を 5 と 8 にしている
- 2本の配線の端をつなぐ3本目の配線を引いている

# Test
## Step
3本目の配線をクリックする
## Expect
［プロパティ］の［線番］に 5 または 8 が表示される

## Step
［線番］を 6 に変更して［適用］をクリックする
## Expect
変更前に表示されていた線番が、図面で 6 に変わる
もう一方の線番は変わらない
