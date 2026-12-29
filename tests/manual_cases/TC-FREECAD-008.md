---
id: TC-FREECAD-008
title: 実測の長さが書き戻され元に戻すは1回になる
objective: 書き戻しと取り消しを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/freecad/write-back-lengths
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- 1本の配線に、長さ500mmのDraft Wireを対応付けている

# Test
## Step
［Wires］タブで［Measure routes → write back lengths］をクリックする
## Expect
「measured length(s) to MadakeCAD?」を含む確認の画面が表示される

## Step
［はい］（FreeCADの表示言語が英語の場合は［Yes］）をクリックする
## Expect
対象の行の［Length m］が0.5、［Source］が freecad になる

## Step
MadakeCADで［元に戻す (Ctrl+Z)］（macOSは［元に戻す (Cmd+Z)］）を1回クリックする
## Expect
配線の長さと出所が書き戻し前の値に戻る
