---
id: TC-CLI-004
title: partsで部品DBを検索できる
objective: 型番の一部で部品が検索できることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- 部品DBにデモの部品3件が登録されている

# Test
## Step
madake parts DEMO を実行する
## Expect
「部品: 3件」と DEMO-RY-24、DEMO-FU-2A、DEMO-TB-6P が表示される

## Step
madake parts NOTFOUND を実行する
## Expect
「該当する部品がありません。」が表示される
