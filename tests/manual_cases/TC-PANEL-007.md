---
id: TC-PANEL-007
title: ピッチなしの等間隔は3つ以上が必要
objective: 部品が2つでは自動の等間隔が実行されないことを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/panel/align
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートで K1 と F1 を選択し、［ピッチ］は空欄である

# Test
## Step
［等間隔］をクリックし、［水平に等間隔］をクリックする
## Expect
部品は移動せず、画面下部に「select at least 3 footprints to distribute」を含むメッセージが表示される
