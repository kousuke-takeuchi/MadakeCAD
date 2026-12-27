---
id: TC-WIRE-020
title: 2つの線番があるネットの線番を1つにそろえる
objective: 1つのネットにある2つの線番が表示され、表示している線番にそろえられることを確認する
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
［プロパティ］に「このネットには線番 5 と 8 があります。5 を表示しています。」が表示される

## Step
［5 にそろえる］をクリックする
## Expect
3本の配線の線番が 5 になり、警告が消える
