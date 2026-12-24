---
id: TC-FREECAD-011
title: 計測の長さを手作業で変更すると手入力になる
objective: 出所の変化を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/freecad/check-in-madakecad
---
# Setup
- demo-conveyor.mdkproj を開いている
- 1本の配線にFreeCADの書き戻しを行っている

# Test
## Step
MadakeCADでその配線を選択する
## Expect
［長さ m］の横に［FreeCAD計測］が表示される

## Step
［長さ m］を「1.2」に変更して［適用］をクリックする
## Expect
［FreeCAD計測］がなくなり、ステータスバーに「FreeCADで計測した長さを手入力で上書きしました」を含む文が表示される
