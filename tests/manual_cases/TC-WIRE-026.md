---
id: TC-WIRE-026
title: 「シートと行」の書式で採番する
objective: 書式を保存すると次の採番から使われ、既存の線番は変わらないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- 1枚目の左上に配線を1本引き、線番を 7 にしている
- 同じシートにもう1本の配線を引いている

# Test
## Step
［回路図］タブの［線番の書式］をクリックし、［シートと行］を選択する
## Expect
［プレビュー］に 01A1 の形の番号が表示される

## Step
［保存］をクリックする
## Expect
線番 7 は変わらない

## Step
［線番］をクリックし、［採番］をクリックする
## Expect
線番のなかった配線に、01 とゾーンの行の記号で始まる番号が付く

## Step
［回路図］タブの［線番］をクリックする
## Expect
［線番の書式］に「シートと行」と番号の例が表示される
