---
id: TC-SIM-012
title: 存在しないケース名はエラーになる
objective: --case の誤りのメッセージを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/simulation/command-line
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる

# Test
## Step
ターミナルで madake sim --case なし を実行する
## Expect
「計算ケース「なし」がありません (あるケース:」を含むメッセージが表示される
