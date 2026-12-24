---
id: TC-FREECAD-006
title: 3Dモデルがない部品は挿入できず理由が表示される
objective: 挿入できない場合の案内を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/freecad/link-parts
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- L1の型番が部品DBにない

# Test
## Step
［Parts］タブをクリックする
## Expect
部品の一覧が表示される

## Step
L1の行を選択して［Insert 3D model］をクリックする
## Expect
状態の行に「no insertable 3D model」を含む文が表示され、FreeCADに何も追加されない
