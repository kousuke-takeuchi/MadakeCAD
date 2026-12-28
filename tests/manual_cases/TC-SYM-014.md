---
id: TC-SYM-014
title: 電磁弁の配置と計算
objective: 電磁弁が負荷として計算されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/symbols/sensors-valves
---
# Setup
- demo-empty.mdkproj を開いている
- 電池を配置している

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［電磁弁(ソレノイドコイル)］を配置し、電池に配線する
## Expect
参照記号「SV1」が付く

## Step
定格電流に「0.2」を入力し、シミュレーションを表示する
## Expect
SV1に0.2Aが流れる
