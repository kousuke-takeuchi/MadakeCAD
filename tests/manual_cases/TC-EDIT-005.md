---
id: TC-EDIT-005
title: DINレールは回転できず件数が表示される
objective: 変更できない要素がある場合の表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートを表示している

# Test
## Step
DINレールを選択し、`R` キーを使う
## Expect
DINレールは変化せず、ステータスバーに「選択した要素のうち1個は変更していません。DINレールは回転できません。部品に結び付けた銘板は部品に合わせて移動します」が表示される
