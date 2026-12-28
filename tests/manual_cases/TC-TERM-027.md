---
id: TC-TERM-027
title: ジャンパの種類を選択して離れた端子に描ける
objective: 種類の指定と、離れた端子のジャンパの描き方を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/jumpers
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(8極) TB1 を配置している
- 端子台エディタで TB1 を表示している

# Test
## Step
端子2の行、端子5の行の順にクリックし、［ジャンパ生成］をクリックする
## Expect
「端子 3 から 4 には接続しません。」が表示される

## Step
［電線 (離れた端子に適します)］を選択し、［作成］をクリックする
## Expect
［ジャンパ］列に「2-5 電線」が表示される

## Step
端子台エディタを閉じる
## Expect
端子台の左側に、端子2と端子5を黒丸でつなぐ細い線が表示される

## Step
［読み込み/書き出し］タブの［SVG...］で書き出したファイルを開く
## Expect
画面と同じ線と黒丸が表示される
