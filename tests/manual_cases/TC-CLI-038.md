---
id: TC-CLI-038
title: 接続ごとの線番を採番する
objective: 接続ごとの書式で、分岐したネットの電線それぞれに番号が付くことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、新しいプロジェクトを開いている
- madake コマンドをインストールしている
- 抵抗を3個配置し、1個目と2個目を電線でつなぎ、その電線の途中から3個目へ分岐する電線を引いている

# Test
## Step
madake wire-numbering --preset per-connection を実行し、続けて madake renumber を実行する
## Expect
図面に線番 1 と 2 が表示される

## Step
madake wire-numbers を実行する
## Expect
線番 1 と 2 のそれぞれに「接続 1 件」と表示される

## Step
madake undo を実行する
## Expect
図面の線番 1 と 2 が消える
