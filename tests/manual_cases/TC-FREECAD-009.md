---
id: TC-FREECAD-009
title: 確認で［No］を選ぶと書き込まれない
objective: 取り消しの場合の動作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/freecad/write-back-lengths
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- 1本の配線にDraft Wireを対応付けている

# Test
## Step
［Measure routes → write back lengths］をクリックし、確認の画面で［No］をクリックする
## Expect
MadakeCADの配線の長さは変わらない
