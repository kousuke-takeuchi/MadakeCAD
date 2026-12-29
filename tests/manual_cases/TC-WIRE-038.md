---
id: TC-WIRE-038
title: 同じ参照記号のケーブルの型番は共通になる
objective: 2つの図が1本のケーブルになることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/cable
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を横切るケーブルを2つ指定し、どちらも芯数を3にしている。2つ目のケーブルの配線の芯は、［接続］の［芯］で芯3に変更し、参照記号を W1 にしている

# Test
## Step
1つ目のケーブルの型番を「SAMPLE-CBL」にして［適用］をクリックする
## Expect
2つ目のケーブルの型番も「SAMPLE-CBL」になる

## Step
元に戻すを1回実行する
## Expect
どちらの型番も元に戻る

## Step
ケーブルを選択し、何も変更しないで［適用］を確認する
## Expect
［適用］をクリックできない
