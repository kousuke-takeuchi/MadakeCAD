---
id: TC-SIM-028
title: 電気特性を入力して元に戻せる
objective: 値の出所の表示と、単位の読み取り、エラーの表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/electrical
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
ランプ L1 を選択する
## Expect
プロパティに「電気特性」が表示され、「定格電流」の欄がある

## Step
「定格電流」に「500 mA」と入力し、［適用］をクリックする
## Expect
「定格電流」が「500 mA」になり、右に「入力」と表示される

## Step
「定格電流」に「3P 20A」と入力する
## Expect
欄の下に「定格電流は「20 A」の形式で入力してください。」と表示される

## Step
別の部品を選択してから、L1 を選択し直す
## Expect
「定格電流」が「500 mA」と表示される

## Step
［元に戻す］をクリックする
## Expect
「定格電流」が、「500 mA」を適用する前の表示に戻る

## Step
L1 の「定格電流」に「500 mA」と入力して［適用］をクリックし、［型番/値］を「SAMPLE-LAMP-2」に変更して［適用］をクリックする
## Expect
「定格電流」が「500 mA」、「入力」のまま変わらない

## Step
［元に戻す］を2回クリックする
## Expect
［型番/値］と「定格電流」が、変更する前の表示に戻る

## Step
L1 の「定格電流」に「1 A」と入力し、［適用］をクリックせずに［やり直し］をクリックする
## Expect
「定格電流」の欄に「1 A」が残る

## Step
端子台を選択する
## Expect
「電気特性」が表示されない
