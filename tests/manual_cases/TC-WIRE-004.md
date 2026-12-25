---
id: TC-WIRE-004
title: Backspace キーで最後の点を削除する
objective: 作図中の点の削除を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
`W` キーを使い、3点をクリックして `Backspace` キーを使い、`Enter` キーを使う
## Expect
最初の2点を結ぶ配線が作成される
