---
id: TC-PARTS-006
title: コマンドラインで部品を検索できる
objective: madake parts の出力を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/parts/search
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる

# Test
## Step
ターミナルで madake parts DEMO を実行する
## Expect
「部品: 3件」と DEMO-FU-2A、DEMO-RY-24、DEMO-TB-6P の行が表示される
