---
id: TC-SHEET-019
title: ドラッグとメニューでシートを並べ替えられる
objective: 行とタブの並びが同じ順で変わることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/organize-sheets
---
# Setup
- demo-conveyor.mdkproj を開いている

# Test
## Step
［プロジェクト マネージャー］の最後の行を先頭の行の上へドラッグする
## Expect
青い線が表示され、離すと先頭へ移動する。タブも同じ順になる

## Step
先頭の行を右クリックする
## Expect
［上へ移動］を選択できない

## Step
先頭のタブを右クリックし、［右へ移動］を選択する
## Expect
タブが1つ右へ移動し、行も同じ順になる

## Step
タブをドラッグし、離す前に `Esc` キーを押す
## Expect
順番は変わらない
