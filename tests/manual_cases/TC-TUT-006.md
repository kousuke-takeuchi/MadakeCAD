---
id: TC-TUT-006
title: 三相電動機の正逆転回路を作成できる
objective: 正逆転のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/forward-reverse
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から5を操作する
## Expect
マクロの挿入でPB3とK2の回路が追加され、コピーした主接点の参照記号をK2にすると、K2のコイルと同じ機器になる

## Step
ページの手順6から10を操作する
## Expect
参照記号の振り直しで、逆転中の表示灯がL2、過負荷の表示灯がL3になり、K1とK2は変わらない

## Step
線番を付けて検証し、シミュレーションで正転と逆転を確認する
## Expect
エラーが表示されず、片方の運転中にもう一方の接触器は動作しない。PB2とPB3を同時に操作すると「接点の状態が安定しません。」で始まる指摘が表示される

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
完成した図面が表示される
