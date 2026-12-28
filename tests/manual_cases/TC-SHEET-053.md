---
id: TC-SHEET-053
title: 機能シートを下書きして照合する
objective: 下書きと照合の結果の表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/draft-sheet
---
# Setup
- 新しいプロジェクトを開いている
- サンプルの 01-push-button-lamp.mdkproj の場所がわかる

# Test
## Step
［プロジェクト］タブの［機能シートの下書き...］をクリックし、［参照...］で 01-push-button-lamp.mdkproj を指定する
## Expect
左の表に PB1、L1 などの機器とピンの数が表示される
## Step
［シート名］に「下書き」と入力し、PS1、PB1、L1 を順に選択して矢印のボタンで列に追加し、［下書きを作成］をクリックする
## Expect
シート「下書き」が追加されて表示され、「シート「下書き」を作成しました」という通知が表示される。続けて照合の結果が表示される
## Step
［元に戻す］を1回クリックする
## Expect
追加したシートがなくなる
