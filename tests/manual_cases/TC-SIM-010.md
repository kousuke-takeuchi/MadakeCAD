---
id: TC-SIM-010
title: 定格超過がないときの表示を確認できる
objective: 超過がないときのメッセージを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/simulation/ratings
---
# Setup
- demo-empty.mdkproj を開いている
- ［回路図］タブの［部品挿入］から［直流電源］と［ランプ］を1つずつ配置し、2本の配線で輪になるように接続している
- ランプの［型番/値］に「24V 5W」を入力し、［適用］をクリックしている
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示され、「計算済み」と表示される

## Step
［定格超過］の欄を確認する
## Expect
［定格を超えた所はありません］が表示される
