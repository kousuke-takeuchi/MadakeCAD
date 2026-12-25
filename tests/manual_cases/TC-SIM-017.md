---
id: TC-SIM-017
title: 注意がパネルに表示される
objective: 図面にない参照記号などの注意がパネルに表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/run
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示され、「計算済み」と表示される

## Step
［条件］の入力欄に「Z9.current_a=1」を入力し、［追加］をクリックする
## Expect
帯の下に「注意 … 件」が表示される

## Step
一覧が閉じている場合は「注意 … 件」をクリックする
## Expect
「置き換え指定の参照記号 Z9 が図面にありません」と、「図面の状態で開いている接点:」で始まる行が表示される
