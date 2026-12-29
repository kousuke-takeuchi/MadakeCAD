---
id: TC-TERM-031
title: 端子の少ない端子台でも付属品の画面全体が表示される
objective: 端子台エディタの指定の画面が切れず、ボタンをクリックできることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/accessories
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(4極) TB1 を配置している
- 端子台エディタで TB1 を表示している

# Test
## Step
［付属品］をクリックし、［行を追加］を3回クリックする
## Expect
［付属品］の画面の全体が表示され、行が3つ追加される。［適用］と［キャンセル］をクリックできる位置に表示される
