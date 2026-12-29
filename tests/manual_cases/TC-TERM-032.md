---
id: TC-TERM-032
title: 端子の少ない端子台でも予備挿入の画面全体が表示される
objective: 端子台エディタの指定の画面が切れず、ボタンをクリックできることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/add-spare-terminals
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(4極) TB1 を配置している
- 端子台エディタで TB1 を表示している

# Test
## Step
［予備挿入］をクリックする
## Expect
［予備端子の挿入］の画面の全体が表示され、［適用］をクリックできる位置に表示される。プレビューの端子台は「端子台」の名前と極数で表示される
