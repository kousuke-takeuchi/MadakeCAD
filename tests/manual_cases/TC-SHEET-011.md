---
id: TC-SHEET-011
title: グローバル既定は開いている図面を変えない
objective: 新しい図面にだけ適用されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/frame-template
---
# Setup
- demo-conveyor.mdkproj を開いている
- ［グローバル既定］の図枠が JIS A3 横 である
- このテストの後で［グローバル既定］を JIS A3 横 に戻す

# Test
## Step
図枠テンプレートの画面で［JIS A4 縦］と［グローバル既定］を選択して［OK］をクリックする
## Expect
開いている図面の図枠は変わらない

## Step
［ホーム］タブの［新規］をクリックする
## Expect
新しいプロジェクトの図枠が JIS A4 縦 の様式になる
