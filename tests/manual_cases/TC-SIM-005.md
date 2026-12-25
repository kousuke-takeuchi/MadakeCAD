---
id: TC-SIM-005
title: 形式の違う条件は追加されない
objective: 読み取れない条件でメッセージが表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/conditions
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示される

## Step
［条件］の入力欄に「abc」を入力し、［追加］をクリックする
## Expect
［「参照記号.属性=値」「操作 参照記号」「開路 参照記号」「短絡 ネット名」のいずれかの形式で入力してください］が表示され、条件は追加されない

## Step
［条件］の入力欄に「短絡 NOTHING」を入力し、［追加］をクリックする
## Expect
同じメッセージが表示され、条件は追加されない
