---
id: TC-WIRE-003
title: 折れ曲がりの向きを切り替える
objective: /、H、V キーを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
`W` キーを使い、始点をクリックして斜め右下にカーソルを移動する
## Expect
横方向から縦方向に曲がる仮の線が表示される

## Step
`/` キーを使う
## Expect
縦方向から横方向に曲がる形に変わる

## Step
`H` キーを使う
## Expect
横方向から曲がる形に変わる

## Step
`V` キーを使う
## Expect
縦方向から曲がる形に変わる
