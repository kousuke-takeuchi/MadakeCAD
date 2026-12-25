---
id: TC-WIRE-007
title: 点が1つの状態で確定しても配線は作成されない
objective: 確定の境界を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
`W` キーを使い、1点をクリックして `Enter` キーを使う
## Expect
配線は作成されない
