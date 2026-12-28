---
id: TC-SIM-040
title: 限時動作タイマの経過前と経過後
objective: 限時接点が操作した状態だけで切り替わることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/timer
---
# Setup
- demo-empty.mdkproj を開いている
- 電池、限時動作タイマのコイル、限時接点の先のランプを配線している

# Test
## Step
シミュレーションを表示する
## Expect
ランプは消灯し、注意に「K1: 限時接点は、設定時間の経過前の状態で計算しています」が表示される

## Step
限時接点を右クリックし、［操作した状態にする］を選択する
## Expect
ランプに電流が流れる

## Step
［操作を解除］を選択する
## Expect
ランプは消灯に戻る
