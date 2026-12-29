---
id: TC-CLI-027
title: 図形をコマンドで回転、反転できる
objective: transform_entities で図形を回転、反転できることと、実行できない指定が拒否されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-transform
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- 制御回路 シートに横長の矩形の図形がある
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- rotate.json は ids が矩形のIDで transform が {"kind":"rotate"} の transform_entities になっている
- mirror.json は ids が矩形のIDで transform が {"kind":"mirror_x","pivot":{"x":200,"y":100}} の transform_entities になっている
- unknown.json は ids に存在しないID 00000000-0000-0000-0000-000000000000 を指定している

# Test
## Step
madake exec <デモ>/rotate.json を実行する
## Expect
矩形が縦長になる

## Step
madake exec <デモ>/mirror.json を実行する
## Expect
矩形が x=200 mm の縦線で折り返した位置に移動する

## Step
madake exec <デモ>/unknown.json を実行する
## Expect
entity not found を含むエラーが表示され、図面は変わらない

## Step
回転すると端がほかの配線の途中に重なる配線を2本描き、片方の配線のIDを指定した {"kind":"rotate"} の join.json を madake exec で実行する
## Expect
「接続が変わる」を含むエラーが表示され、図面は変わらない
