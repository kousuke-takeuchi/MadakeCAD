---
id: TC-FREECAD-010
title: 配置が書き戻される
objective: 配置の同期を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/freecad/sync-placements
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- F1を直方体に対応付けている

# Test
## Step
直方体を X=120、Y=45.5 に移動し、Z軸まわりに90°回転する
## Expect
直方体の位置と向きが変わる

## Step
［Parts］タブで［Sync placements］をクリックする
## Expect
［Placement］の列に「(120, 45.5, 0) mm / 90°」が表示される

## Step
MadakeCADでF1を選択する
## Expect
［3D対応付け］に同じ配置が表示される
