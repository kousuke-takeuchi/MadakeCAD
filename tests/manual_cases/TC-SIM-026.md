---
id: TC-SIM-026
title: 部品ごとの結果を表で確認できる
objective: 表の列、値のない欄、未評価の理由、件数のボタンによる絞り込みを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/ratings
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている
- ウィンドウの幅を 1024 ピクセルにしている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
「参照記号」「部品」「電圧」「電流」「定格」「判定」の列の表が表示される。値がない欄は「なし」と表示される

## Step
表を確認する
## Expect
定格を比べていない部品の［判定］は「未評価: 」で始まる文になり、「定格内」は表示されない

## Step
見出しの［未評価］のボタンをクリックする
## Expect
未評価の行が非表示になり、「絞り込みにより … 件を表示していません。」と表示される
