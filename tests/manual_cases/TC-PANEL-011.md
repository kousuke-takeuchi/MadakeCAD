---
id: TC-PANEL-011
title: 部品の中心どうしの寸法が追従する
objective: 部品を移動すると寸法の値が変わることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/dimension
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートで K1 と F1 を同じレール上に配置している

# Test
## Step
［パネル］タブの［寸法］をクリックし、K1、F1 の順にクリックする
## Expect
水平の寸法線と値が表示される

## Step
Esc キーで作図を終了してから、F1 をドラッグして右に移動する
## Expect
寸法の値が大きくなる

## Step
寸法線をクリックする
## Expect
［プロパティ］に寸法の内容が表示され、［適用］は表示されない
