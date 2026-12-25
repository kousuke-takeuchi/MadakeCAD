---
id: TC-EDIT-022
title: 何もコピーしていない場合は貼り付けが始まらない
objective: コピー前の貼り付けを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/editing/copy-paste
---
# Setup
- アプリを起動した直後に demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
何もコピーせずに `Ctrl+V`（macOSは `Cmd+V`）を使う
## Expect
仮表示は表示されず、図面は変わらない
