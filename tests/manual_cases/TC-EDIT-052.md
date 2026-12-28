---
id: TC-EDIT-052
title: 部品を並べ直して元に戻す
objective: 並べ直しが1回の操作になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/arrange
---
# Setup
- 部品の位置がそろっていない回路図シートを開いている

# Test
## Step
［回路図］タブの［部品の並べ直し］をクリックし、［並べ直す］をクリックする
## Expect
部品が整列し、配線が引き直されて、通知が表示される
## Step
通知の［元に戻す］をクリックする
## Expect
部品と配線が並べ直しの前の状態に戻る
