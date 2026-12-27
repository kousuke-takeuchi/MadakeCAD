---
id: TC-WIRE-028
title: 信号のネットラベルには線番が付き、電源のネットラベルには付かない
objective: ネットラベルの名前によって、採番の対象が決まることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- つながっていない2本の配線を引き、始点にネットラベル EMG と P24 を1つずつ置いている

# Test
## Step
［回路図］タブの［線番］をクリックし、［未採番のみ］を選択する
## Expect
表の［未採番］の件数が 1 になる

## Step
［採番］をクリックする
## Expect
EMG の配線に線番 1 が表示され、P24 の配線には線番の位置に P24 が表示される

## Step
P24 の配線をクリックする
## Expect
［プロパティ］の［線番］の欄に P24 が薄く表示され、「未採番」は表示されない
