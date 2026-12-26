---
id: TC-SHEET-010
title: 図枠テンプレートをプロジェクトに適用できる
objective: 全シートの図枠が変わり、元に戻せることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/frame-template
---
# Setup
- demo-conveyor.mdkproj を開いている

# Test
## Step
［プロジェクト］タブの［図枠テンプレート］をクリックし、［JIS A4 縦］と［このプロジェクト］を選択して［OK］をクリックする
## Expect
図枠が JIS A4 縦 の様式になる

## Step
「入出力」シートのタブをクリックする
## Expect
同じ様式の図枠が表示される

## Step
［元に戻す］をクリックする
## Expect
全シートの図枠が JIS A3 横 になる

## Step
盤レイアウトシートを追加し、ステータスバーの［尺度 1:1］をクリックして 1:5 を選択してから、［プロジェクト］タブの［図枠テンプレート］をクリックする
## Expect
プレビューに図枠全体が表示される
