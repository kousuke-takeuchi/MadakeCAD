---
id: TC-WIRE-009
title: 境界だけを移動すると含まれる配線が変わる
objective: 移動で対象が変わることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/harness
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を2本引き、2本を囲むハーネス境界を作成している

# Test
## Step
ハーネス境界の破線を、配線を囲まない位置へドラッグする
## Expect
配線は移動せず、［プロパティ］の［含む電線］が「0本」になる
