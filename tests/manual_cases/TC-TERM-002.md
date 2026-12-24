---
id: TC-TERM-002
title: 端子台がないシートでは案内が表示される
objective: 端子台がないシートで開いた場合の案内を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/terminals/open-editor
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「入出力」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
「このシートにはまだ端子台がありません。「部品挿入」から配置してください。」と表示される
