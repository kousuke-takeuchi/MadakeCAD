---
id: TC-TERM-003
title: madake terminals で端子台の一覧を表示できる
objective: コマンドラインで端子台の一覧が表示されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/terminals/list-terminals
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- ターミナルで madake コマンドを実行できる

# Test
## Step
ターミナルで madake terminals を実行する
## Expect
「端子台: 1 台」と表示され、参照記号、極数、段数、型番、ジャンパ、シート、entity id の列に X1 が表示される
