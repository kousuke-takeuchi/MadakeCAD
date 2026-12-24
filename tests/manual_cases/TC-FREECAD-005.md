---
id: TC-FREECAD-005
title: 部品DBの3Dモデルを挿入できる
objective: 3Dモデルの挿入を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/freecad/link-parts
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- 部品DBの DEMO-FU-2A の model_3d に、用意した STEP ファイルのパスを登録している（Link API または MCP の upsert_part を使う）
- F1の［型番/値］が DEMO-FU-2A になっている

# Test
## Step
［Parts］タブをクリックする
## Expect
部品の一覧が表示される

## Step
F1の行を選択して［Insert 3D model］をクリックする
## Expect
FreeCADにモデルが追加され、［FreeCAD object］の列にオブジェクト名が表示される
