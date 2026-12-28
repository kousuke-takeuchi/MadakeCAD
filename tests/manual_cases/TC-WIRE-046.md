---
id: TC-WIRE-046
title: 選んだ線色と線径で配線を引ける
objective: 現在の電線種別が新しい配線に使われ、再起動後も残ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている
- 直流電源とランプを配置している

# Test
## Step
［回路図］タブの［配線］グループで線色と線径の表示をクリックし、［線色］の青と［線径 (sq)］の 22 を選ぶ
## Expect
表示が［青 22sq］になる

## Step
直流電源の端子とランプの端子を配線し、配線を選択する
## Expect
［プロパティ］の［色］が青、［線径］が 22 sq と表示される

## Step
アプリを終了して起動し直す
## Expect
［配線］グループの表示が［青 22sq］のままで、［最近使った電線］に青 22sq が表示される
