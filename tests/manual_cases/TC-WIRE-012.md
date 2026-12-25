---
id: TC-WIRE-012
title: ケーブルの線を回転、反転する
objective: 線の向きの変更を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/cable
---
# Setup
- demo-empty.mdkproj を開いている
- 平行な配線を2本引き、横切るケーブルを1つ指定している

# Test
## Step
ケーブルの線を選択し、`R` キーを使う
## Expect
ケーブルの線が回転し、［芯線割当］の内容は変わらない

## Step
`X` キーを使う
## Expect
ケーブルの線が左右に反転する
