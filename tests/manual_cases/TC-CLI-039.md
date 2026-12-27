---
id: TC-CLI-039
title: 電位名の書式で採番する
objective: 電位名の書式で、電位を指定したラベルの名前が線番に入ることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、新しいプロジェクトを開いている
- madake コマンドをインストールしている
- 電線を1本引き、その端にネットラベル「CTRL」を付けている

# Test
## Step
madake potentials --json で CTRL の sheet_id と entity_id を確認し、madake potential-set <sheet_id> <entity_id> --kind dc --volts 24 を実行する
## Expect
madake potentials で CTRL が「直流」「24 V」と表示される

## Step
madake wire-numbering --preset by-potential を実行し、続けて madake renumber を実行する
## Expect
図面の電線に線番 CTRL-1 が表示される

## Step
アプリの［線番］から［線番の書式］を開く
## Expect
書式に［電位名］があり、［番号を最初に戻す］が［電位ごと］になっている
