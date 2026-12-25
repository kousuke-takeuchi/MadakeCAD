---
id: TC-WIRE-002
title: Esc キーで作図中の配線を取り消す
objective: 取り消しと終了の違いを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
`W` キーを使い、2点をクリックして `Esc` キーを使う
## Expect
配線は作成されず、配線の状態が続く

## Step
`Esc` キーをもう一度使う
## Expect
選択の状態になり、ステータスバーが基本の案内に戻る
