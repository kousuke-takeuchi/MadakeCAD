---
id: TC-FREECAD-007
title: 経路の下書きが配線に対応付けられる
objective: 経路の下書きの作成を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/freecad/route-wires
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- FreeCADに直方体を2つ作成し、位置を離している
- 直方体2つを、同じネットに接続する部品（F1とPB2）に対応付けている

# Test
## Step
［Sheet］で「制御回路」を選択し、［Wires］タブをクリックする
## Expect
配線の一覧が表示される

## Step
［Create route stubs］をクリックする
## Expect
直線のオブジェクトが作成され、［Route object］の列に表示される

## Step
もう一度［Create route stubs］をクリックする
## Expect
同じ配線の直線は追加されない
