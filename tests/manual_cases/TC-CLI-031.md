---
id: TC-CLI-031
title: 配線の角にあるピンの部品を移動しても接続が保たれる
objective: transform_entities で移動した部品のピンへ、元の位置から配線が追加されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-transform
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- 制御回路 シートに、ほかの部品2つをつなぐL字の配線があり、その角に抵抗器の右のピンが載っている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- move-corner.json は ids が抵抗器のIDで transform が {"kind":"translate","dx":0,"dy":10} の transform_entities になっている

# Test
## Step
madake exec <デモ>/move-corner.json を実行する
## Expect
抵抗器が下へ10 mm移動し、L字の配線は動かず、角から抵抗器のピンまでの配線と、角の接続点が追加される

## Step
madake undo を1回実行する
## Expect
抵抗器が移動前の位置に戻り、追加された配線と接続点がなくなる
