---
id: TC-CLI-026
title: ウィンドウの外から部品を移動しても配線が追従する
objective: transform_entities で移動した部品に配線が接続したままになることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-transform
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- move-part.json の sheet_id が 制御回路 シートのID、ids が配線の接続している部品1つのIDで、transform が {"kind":"translate","dx":0,"dy":10} になっている

# Test
## Step
madake exec <デモ>/move-part.json を実行する
## Expect
部品が下へ10 mm移動し、配線は部品のピンに接続したままになる

## Step
madake undo を1回実行する
## Expect
部品と配線が移動前の位置に戻る
