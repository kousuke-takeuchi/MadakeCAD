---
id: TC-WIRE-037
title: 配線の芯を空きの芯に変更する
objective: 接続の［芯］で芯を選び直せることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/cable
---
# Setup
- demo-empty.mdkproj を開いている
- 線色が黒の平行な配線を2本引き、横切るケーブルを1つ指定して、芯数を3にしている

# Test
## Step
芯1の配線を選択し、［プロパティ］の［接続］の［芯］の一覧を開く
## Expect
芯1と芯2に「(黒)」と表示される。芯2は選択できず、芯3に「空き」と表示される

## Step
芯3を選択して［適用］をクリックする
## Expect
［芯］が芯3になる

## Step
元に戻すを1回実行する
## Expect
［芯］が芯1に戻る
