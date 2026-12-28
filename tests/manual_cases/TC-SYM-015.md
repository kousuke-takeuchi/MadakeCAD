---
id: TC-SYM-015
title: 6端子の電動機は判定しない
objective: 電流を判定しない理由が表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/symbols/sensors-valves
---
# Setup
- demo-empty.mdkproj を開いている
- 電池を配置している

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［三相電動機(6端子)］を配置し、U1とV1を電池に配線する
## Expect
参照記号「M1」が付く

## Step
図面の検証を実行する
## Expect
「M1: 6端子の電動機は、結線 (スター、デルタ) ごとの計算に対応していないため、判定していません」が表示される
