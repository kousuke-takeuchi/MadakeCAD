---
id: TC-MACRO-002
title: 何も選択していないと保存の画面は開かない
objective: 選択がない状態で［マクロとして保存］をクリックした場合の動作を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/macros/save
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示し、何も選択していない

# Test
## Step
［回路図］タブの［マクロとして保存］をクリックする
## Expect
保存の画面は開かず、画面下部に「マクロ: 保存する回路を先に選択してください」が表示される
