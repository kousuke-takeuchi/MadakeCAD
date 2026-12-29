---
id: TC-REPORT-052
title: ケーブルの芯に割り当てた配線が電線切断リストに出力されない
objective: ケーブルの芯を1本の電線として切断する行がないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-cut
---
# Setup
- 見本ファイル 04-motor-starter.mdkproj を開いている

# Test
## Step
［レポート］タブをクリックし、［From-To電線リスト］をクリックする
## Expect
［帳票の生成］の画面が開く

## Step
［帳票:］で［電線切断リスト］、［出力形式:］で［CSV］を選択し、［参照...］で保存先に wire-cut.csv を指定して、［生成］をクリックする
## Expect
指定した場所にファイルが作成される

## Step
作成した wire-cut.csv を開く
## Expect
端子台 X1 とモータ M1 をつなぐ行（M1:U、M1:V、M1:W）と、PE2:1 と X1:4 をつなぐ行がない。遮断器、電磁接触器、サーマルリレーをつなぐ配線の行はある
