---
id: TC-MACRO-007
title: マクロのフォルダを画面から開ける
objective: リボンのボタンで利用者のマクロのフォルダが開くことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/macros/delete
---
# Setup
- demo-empty.mdkproj を開いている
- マクロ「自己保持回路」が保存されている

# Test
## Step
［管理］タブをクリックし、［ライブラリ］の［マクロのフォルダ］をクリックする
## Expect
OSのファイル管理アプリでマクロのフォルダが開き、json ファイルが表示される
