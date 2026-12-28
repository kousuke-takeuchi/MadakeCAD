---
id: TC-SHEET-061
title: 端子台を下書きする
objective: 端子台の配置、端子番号、接続を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/draft-sheet
---
# Setup
- 新しいプロジェクトを開いている
- サンプルの 10-conveyor-panel.mdkproj の場所がわかる

# Test
## Step
［機能シートの下書き...］を開き、［参照...］で 10-conveyor-panel.mdkproj を指定する
## Expect
左の表に X1 が表示され、ピンの数は 4 である
## Step
［シート名］に「端子台」と入力し、X1 を1列目、M1 を2列目に追加して、［下書きを作成］をクリックする
## Expect
端子番号 1 から 4 を持つ X1 が1つ配置され、M1 と配線でつながる。配線は端子台の図記号の中を通らない。「元の図と接続が一致しました」で始まる通知が表示される
## Step
［元に戻す］を1回クリックする
## Expect
シート「端子台」がなくなる
