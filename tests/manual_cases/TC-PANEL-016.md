---
id: TC-PANEL-016
title: 図枠に収まらない盤の外形を描くと、収まる尺度を案内する
objective: 通知が1回表示され、ボタンで尺度が変わることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/scale
---
# Setup
- 盤レイアウトシート (A3 横、尺度 1:1) を表示している
- 盤の外形はまだ描いていない

# Test
## Step
［パネル］タブの［盤筐体］をクリックし、図枠より大きい盤の外形をドラッグして描く
## Expect
「盤枠が図枠に収まりません」の通知と、収まる尺度のボタンが表示される

## Step
通知のボタンをクリックする
## Expect
尺度が変わり、盤の外形全体が図枠の中に表示される
