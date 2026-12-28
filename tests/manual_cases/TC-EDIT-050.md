---
id: TC-EDIT-050
title: 選択した配線を引き直す
objective: 引き直しの結果と元に戻す操作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/reroute
---
# Setup
- 配線が2本以上ある回路図シートを開いている

# Test
## Step
配線を1本選択し、［回路図］タブの［配線の引き直し］をクリックする
## Expect
［対象］に［選択した配線 (1 本)］が表示され、［現在のシート］が選択されている
## Step
［選択した配線 (1 本)］を選択して［引き直す］をクリックする
## Expect
結果の通知が表示される。接続点と部品の接続は変わらない
