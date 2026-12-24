---
id: TC-IMPORT-004
title: 配線レイヤがないDXFはレイヤを選択して再度読み込める
objective: 配線レイヤのボタンで、選択したレイヤだけが配線になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/import/dxf
---
# Setup
- demo-empty.mdkproj を開いている
- 線分のレイヤーが LINES と OUTLINE の2つで、WIRE を含むレイヤーがない demo-import-nolayer.dxf がある

# Test
## Step
［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］をクリックし、demo-import-nolayer.dxf を指定する
## Expect
すべての線分が配線になり、［配線レイヤ］に LINES と OUTLINE のボタンが表示される

## Step
［LINES］をクリックし、［Yes］（Windowsでは［はい］）をクリックする
## Expect
LINES の線分だけが配線として表示される
