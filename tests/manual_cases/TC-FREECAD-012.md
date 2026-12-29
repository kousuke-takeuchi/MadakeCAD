---
id: TC-FREECAD-012
title: 対応付けを解除した経路は次の計測で対象外になる
objective: ［Unlink］した経路が再び対応付けられないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/freecad/write-back-lengths
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- 2本の配線に、Draft Wireを1本ずつ対応付けている

# Test
## Step
［Wires］タブで、対応付けた配線の行を1つ選択し、［Unlink］をクリックする
## Expect
- 選択した行の［Route object］が空になる
- 解除したDraft Wireのプロパティの一覧に`madake_id`が表示されない

## Step
［Measure routes → write back lengths］をクリックする
## Expect
確認の画面に表示される件数が1件になる

## Step
［はい］（FreeCADの表示言語が英語の場合は［Yes］）をクリックする
## Expect
- 解除した行の［Route object］は空のままになる
- 解除した行の［Length m］と［Source］は変わらない
