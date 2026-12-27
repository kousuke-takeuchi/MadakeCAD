---
id: TC-CLI-040
title: 接続ごとの線番をネットごとに戻す
objective: 単位をネットに戻しても採番するまで線番が残り、採番すると確定の線番がネットの線番になることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、新しいプロジェクトを開いている
- madake コマンドをインストールしている
- 抵抗を3個配置し、1個目と2個目を電線でつなぎ、その電線の途中から3個目へ分岐する電線を引いている
- madake wire-numbering --preset per-connection と madake renumber を実行し、図面に線番 1 と 2 が表示されている

# Test
## Step
分岐の電線を右クリックし、［線番を確定］をクリックする
## Expect
分岐の電線の線番の状態が［確定］になる

## Step
madake wire-numbering --scope net を実行する
## Expect
図面の線番 1 と 2 が変わらない

## Step
madake renumber を実行する
## Expect
図面の線番が、確定した線番 2 だけになる
