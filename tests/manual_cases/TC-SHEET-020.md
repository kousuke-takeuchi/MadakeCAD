---
id: TC-SHEET-020
title: 画面でシートを複製できる
objective: 参照記号と線番の扱いと、通知を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/organize-sheets
---
# Setup
- demo-conveyor.mdkproj を開いている

# Test
## Step
「制御回路」のタブを右クリックし、［複製］を選択する
## Expect
「制御回路 (2)」が直後に追加されて表示され、「「制御回路 (2)」を追加しました。」の通知に、新しい参照記号を付けた部品の数と「線番は未採番です。」が表示される

## Step
通知の［線番を採番...］をクリックする
## Expect
「制御回路 (2)」を対象にした線番の採番の画面が表示される

## Step
画面を閉じ、［元に戻す］をクリックする
## Expect
複製したシートがなくなる
