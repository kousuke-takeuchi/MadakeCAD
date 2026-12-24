---
id: TC-FREECAD-003
title: MadakeCADを起動していないと接続できない理由が表示される
objective: 接続失敗の案内を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/freecad/connect
---
# Setup
- MadakeCADを終了している
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている

# Test
## Step
［MadakeCAD Link］パネルで［Connect］をクリックする
## Expect
「MadakeCAD is not reachable on port 9310」で始まる文が表示される
