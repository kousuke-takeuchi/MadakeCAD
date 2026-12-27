---
id: TC-VERIFY-014
title: 電位の食い違いをエラーにする
objective: 直流電源の+側と-側を1本の電線でつなぐと、電位の食い違いがエラーになることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/verify/read-results
---
# Setup
- 新しいプロジェクトに1枚のシートがある
- 直流電源（DC24V）を配置している

# Test
## Step
直流電源の+側と-側を電線でつなぎ、検証を実行する
## Expect
「ネットの電位が一致していません。」のエラーが表示される。詳細に、直流の + と - の電位とシート名が表示される

## Step
電線を削除して、もう一度検証を実行する
## Expect
電位のエラーが表示されなくなる
