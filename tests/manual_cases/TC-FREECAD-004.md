---
id: TC-FREECAD-004
title: 選択中のオブジェクトを部品に対応付けられる
objective: 対応付けの保存と表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/freecad/link-parts
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- FreeCADに直方体を2つ作成し、位置を離している

# Test
## Step
［Parts］タブをクリックする
## Expect
部品の一覧が表示される

## Step
F1の行を選択し、3Dビューで直方体を1つ選択して［Link selected object］をクリックする
## Expect
［FreeCAD object］の列にオブジェクト名が表示される

## Step
MadakeCADでF1を選択する
## Expect
プロパティの［3D対応付け］にオブジェクト名が表示される
