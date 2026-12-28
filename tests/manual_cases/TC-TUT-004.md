---
id: TC-TUT-004
title: 非常停止とリセットの回路を作成できる
objective: 非常停止回路のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/emergency-stop
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から9を操作する
## Expect
改訂欄に「初版」が表示され、エラーと警告が表示されない

## Step
シミュレーションでPB1を操作する
## Expect
K1が動作し、L1に電流が流れる

## Step
ES1も操作する
## Expect
K1が動作せず、L2に電流が流れる

## Step
新しいケースでPB1を操作し、ES1とPB1の間の配線に［ここで断線］を指定する
## Expect
K1が動作せず、L2に電流が流れる

## Step
ページのリンクから見本ファイルをダウンロードする
## Expect
08-emergency-stop-reset.mdkproj が保存される

## Step
［ホーム］タブの［開く...］から、ダウンロードしたファイルを開く
## Expect
完成した図面が表示される
