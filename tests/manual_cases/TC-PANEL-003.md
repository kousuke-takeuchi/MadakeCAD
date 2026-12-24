---
id: TC-PANEL-003
title: クリックだけでは外形は作成されない
objective: ドラッグせずにクリックした場合に図形が作成されないことを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/panel/draw-enclosure
---
# Setup
- demo-empty.mdkproj を開いている
- 盤レイアウトシートを追加して表示している

# Test
## Step
［パネル］タブの［盤筐体］をクリックし、用紙の上の1点をドラッグせずにクリックする
## Expect
盤の外形は描かれない
