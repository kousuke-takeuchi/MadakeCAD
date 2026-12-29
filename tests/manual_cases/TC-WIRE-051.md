---
id: TC-WIRE-051
title: ハーネスの名前がケーブルの参照記号と重ならない
objective: 自動で付くハーネス名に、ケーブルが使っている番号を使わないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/harness
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を2本引き、ケーブル W1 を作成している

# Test
## Step
［回路図］タブの［ハーネス］をクリックし、配線を囲むようにドラッグする
## Expect
ハーネス境界が作成され、名前が「W2」になる
