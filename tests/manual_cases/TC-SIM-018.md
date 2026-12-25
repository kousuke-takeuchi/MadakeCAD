---
id: TC-SIM-018
title: 図面を編集すると未実行になる
objective: 編集後の結果が古いことが帯に表示され、再実行で更新されることを確認する
priority: high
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
図面の L1 を選択し、Delete キーで削除する
## Expect
帯に「未実行」と「図面を変更したあと、計算していません。再実行すると更新します。」が表示される

## Step
［再実行］をクリックする
## Expect
帯に「計算済み」が表示される
