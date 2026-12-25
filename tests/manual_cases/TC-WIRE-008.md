---
id: TC-WIRE-008
title: ハーネス境界を回転、反転する
objective: 境界の向きの変更を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/harness
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を2本引き、2本を囲むハーネス境界を作成している

# Test
## Step
ハーネス境界の破線をクリックし、`R` キーを使う
## Expect
ハーネス境界が90度回転する

## Step
`X` キーを使う
## Expect
ハーネス境界が左右に反転し、［名前］と［備考］は変わらない
