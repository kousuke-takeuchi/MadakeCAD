---
id: TC-TERM-006
title: 端子の並び順を変更すると帳票の行順も変わる
objective: 並べ替えが表と端子台チャートに反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/sort-terminals
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- X1 の端子5と6にもジャンパを掛けている

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
［並べ替え:］で［ジャンパ順］を選択する
## Expect
端子が 1、2、5、6、3、4 の順に表示される

## Step
［チャートを生成］をクリックし、保存したCSVを開く
## Expect
端子が 1、2、5、6、3、4 の順に出力されている
