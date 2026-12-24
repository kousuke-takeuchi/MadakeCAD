---
id: TC-PLC-008
title: I/O図面のシートを生成できる
objective: 割付表からI/O図面のシートが追加されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/plc/generate-drawing
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「入出力」シートに PLC1（8点）が配置されている

# Test
## Step
［レポート］タブの［I/O図面を生成］をクリックする
## Expect
［I/O図面の生成設定］の画面が表示される

## Step
［縦バス + 横ラング］と［モジュールごとに新しいラダー］を選択し、［生成］をクリックする
## Expect
生成設定の画面が閉じ、シートのタブに「PLC PLC1」が追加される

## Step
割付表を閉じ、「PLC PLC1」シートを開く
## Expect
PLC1 のシンボルと8本の配線が表示される
