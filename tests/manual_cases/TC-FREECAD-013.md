---
id: TC-FREECAD-013
title: 部品の対応付けを解除するとオブジェクトのIDが削除される
objective: ［Unlink］でFreeCADのオブジェクトの`madake_id`が削除されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/freecad/link-parts
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- FreeCAD 1.0以降に MadakeCAD Link アドオンをインストールしている
- FreeCADの［MadakeCAD Link］パネルで［Connect］をクリックして接続している
- ［Parts］タブで、K1 の行にFreeCADのオブジェクトを1つ対応付けている

# Test
## Step
［Parts］タブで K1 の行を選択し、［Unlink］をクリックする
## Expect
- K1 の行の［FreeCAD object］が空になる
- 対応付けていたオブジェクトのプロパティの一覧に`madake_id`が表示されない

## Step
MadakeCADで［元に戻す］を1回クリックし、FreeCADのパネルで［Refresh］をクリックする
## Expect
- K1 の行の［FreeCAD object］にオブジェクト名が表示される
- オブジェクトのプロパティの一覧に`madake_id`は表示されない
