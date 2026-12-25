---
id: TC-EDIT-018
title: Backspace キーで最後の点を削除できる
objective: 作図中の点の削除を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/editing/shapes
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［折れ線］をクリックし、3点をクリックして `Backspace` キーを使い、右クリックする
## Expect
最初の2点を結ぶ折れ線が作成される
