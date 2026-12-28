---
id: TC-EDIT-061
title: 回転と反転でも並んだ配線が重ならない
objective: 部品を回転、反転したときの配線の形を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-empty.mdkproj を開いている
- 配線用遮断器(3極)を2つ、縦に80 mm離して、左右の位置をそろえて配置している
- 上の遮断器の下側の3つの端子と、下の遮断器の上側の3つの端子を、3本のまっすぐな縦の配線で接続している

# Test
## Step
上の遮断器を選択し、`R` キーを1回使う
## Expect
遮断器が90度回転する。3本の配線は端子に接続されたままで、水平と垂直の線だけで描画され、互いに重ならない

## Step
`Ctrl+Z`（macOSは `Cmd+Z`）を1回使ってから、`Y` キーを1回使う
## Expect
遮断器が上下に反転する。3本の配線は遮断器の外側を回って端子に接続され、互いに重ならない

## Step
`Ctrl+Z`（macOSは `Cmd+Z`）を1回使う
## Expect
遮断器と3本の配線が、最初の状態に戻る
