---
id: TC-EDIT-062
title: 重なった配線を検証で確認できる
objective: 別々のネットの配線の重なりが警告として表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-empty.mdkproj を開いている
- 何もない所に、下へ10 mm、右へ30 mm、下へ10 mmの順に曲がる配線を1本作図している
- 同じ形の配線を、1本目から右に10 mmずらした位置に作図している

# Test
## Step
［検証］をクリックする
## Expect
［検証結果］に、警告「別々のネットの配線が重なっています。」が1件表示される

## Step
その行をクリックする
## Expect
重なっている2本の配線が選択される

## Step
2本目の配線だけを選択し、`↓` キーを1回使ってから、もう一度［検証］をクリックする
## Expect
［検証結果］に「別々のネットの配線が重なっています。」が表示されない
