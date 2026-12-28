---
id: TC-SHEET-060
title: 上向きと下向きの端子のラベルが重ならない
objective: 間隔が狭い端子のラベルの配置を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/draft-sheet
---
# Setup
- 新しいプロジェクトを開いている
- サンプルの 10-conveyor-panel.mdkproj の場所がわかる

# Test
## Step
［機能シートの下書き...］を開き、［参照...］で 10-conveyor-panel.mdkproj を指定する。［シート名］に「電源」と入力し、［用紙］で A3、［ピン間隔］で 5.0 を選択する
## Expect
左の表に G1 と CB1 が表示される
## Step
G1 を1列目、CB1 を2列目に追加し、［下書きを作成］をクリックする
## Expect
シート「電源」が表示される。CB1 の下側の3つのラベルは高さが1段ずつ異なり、すべての名前が読める。ラベルは、ほかのラベル、配線、図記号と重ならない
## Step
照合の通知を確認する
## Expect
「元の図と接続が一致しました」で始まる通知が表示される
