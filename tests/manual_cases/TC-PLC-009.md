---
id: TC-PLC-009
title: ラング間隔が2.5の倍数でない場合は生成されない
objective: 不正なラング間隔を入力したときにエラーが表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/plc/generate-drawing
---
# Setup
- demo-conveyor.mdkproj を開いている
- ［I/O図面の生成設定］の画面を開いている

# Test
## Step
［ラング間隔(mm)］に「3」と入力し、［生成］をクリックする
## Expect
「ラング間隔は2.5mmグリッドの正の倍数にしてください」を含むエラーが表示され、シートは追加されない
