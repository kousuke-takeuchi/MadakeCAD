---
id: TC-WIRE-010
title: ハーネス境界の破線以外では選択されない
objective: 選択の位置を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/harness
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を2本引き、2本を囲むハーネス境界を作成している

# Test
## Step
境界の内側の、何もない所をクリックする
## Expect
ハーネス境界は選択されない
