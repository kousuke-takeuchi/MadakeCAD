---
id: TC-FREECAD-002
title: 接続するとプロジェクトとネット一覧が表示される
objective: 接続と一覧表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/freecad/connect
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている

# Test
## Step
FreeCADの［MadakeCAD Link］パネルで［Port］を「9310」にして［Connect］をクリックする
## Expect
状態の行に「搬送コンベヤ制御盤」と「3 sheets」が表示される

## Step
［Sheet］で「制御回路」を選択する
## Expect
［Netlist］タブに P24 と N24 を含むネットが表示される

## Step
MadakeCADで部品を1つ追加する
## Expect
状態の行の symbols の数が1増える
