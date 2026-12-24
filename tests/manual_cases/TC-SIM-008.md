---
id: TC-SIM-008
title: 削除した計算ケースを元に戻せる
objective: ケースの削除と［元に戻す］を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/study-cases
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている
- 計算ケース「P24地絡」が保存されている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示される

## Step
ケースの欄で「P24地絡」を選択する
## Expect
短絡の条件が表示される

## Step
［ケースを削除］をクリックする
## Expect
確認なしで削除され、ケースの欄が［通常］になる

## Step
［元に戻す］を実行し、ケースの欄を開く
## Expect
「P24地絡」が一覧に表示される
