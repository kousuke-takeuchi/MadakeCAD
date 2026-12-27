---
id: TC-EDIT-030
title: 同じ参照記号のデバイスを帳票と書き出しで区別する
objective: 参照記号だけの形式で、帳票と書き出しに位置が付くことと、接点を位置で指定して移せることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/reference
---
# Setup
- TC-EDIT-027 の手順を2つ目のステップまで実施した図面を開いている
- 位置が MP1 の K1 と、位置が MP2 の K1 に、それぞれ配線を接続している

# Test
## Step
電線リストをCSVで書き出して開く
## Expect
2つのリレーが +MP1-K1 と +MP2-K1 と記載され、K1 だけの行がない

## Step
シートをPDFで書き出して開く
## Expect
2つのリレーに +MP1-K1 と +MP2-K1 と表示される。編集中の図面の表示は K1 のまま変わらない

## Step
リレーのa接点を1つ配置し、［参照記号］に K1、［位置 (+)］に MP2 を入力する
## Expect
移す先として +MP2-K1 が表示される

## Step
［適用］をクリックする
## Expect
接点が位置 MP2 の K1 の接点になり、位置 MP1 の K1 は変わらない

## Step
［元に戻す］を1回クリックする
## Expect
接点が、配置したときの参照記号と位置に戻る
