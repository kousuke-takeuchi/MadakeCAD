---
id: TC-EDIT-016
title: 折れ線は Esc キーでも確定する
objective: Esc キーが取り消しではないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/shapes
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［回路図］タブの［折れ線］をクリックし、3点をクリックして `Esc` キーを使う
## Expect
3点を結ぶ折れ線が作成される

## Step
`Esc` キーをもう一度使う
## Expect
折れ線の作図が終了し、選択の状態になる
