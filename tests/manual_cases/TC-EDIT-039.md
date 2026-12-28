---
id: TC-EDIT-039
title: リボンのボタンで回転と反転をする
objective: ［回路図］タブの回転と反転を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
何も選択しない状態で、［回路図］タブの［回転］の表示を確認する
## Expect
［回転］［左右反転］［上下反転］が薄い色で表示される

## Step
配線が接続しているシンボルを1つ選択して、［回転］をクリックする
## Expect
シンボルが90度回転し、配線が追従する

## Step
元に戻す操作を1回行う
## Expect
回転の前の状態に戻る

## Step
［左右反転］をクリックし、続けて［上下反転］をクリックする
## Expect
シンボルが左右、上下の順に反転し、配線が追従する
