---
id: TC-TERM-001
title: 端子台エディターに端子ごとの接続先が表示される
objective: 端子台の接続が図面のとおりに表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/open-editor
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
端子3、4の行を確認する
## Expect
接続先と線番が表示されている

## Step
端子5、6の行を確認する
## Expect
状態に［予備］が表示されている
