---
id: TC-MACRO-009
title: 挿入に失敗すると通知が表示される
objective: 失敗した場合に配置を続けられることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/macros/insert
---
# Setup
- demo-conveyor.mdkproj を開いている
- マクロ「自己保持回路」が保存されている
- 「制御回路」シートを表示している
- マクロの一覧を表示した後に、「自己保持回路」のファイルを MadakeCAD/macros フォルダから別の場所へ移動できる

# Test
## Step
［部品挿入］の［マクロ］タブで「自己保持回路」を選択し、［配置 (R=回転 / Tab=バリアント)］をクリックする。ファイルを別の場所へ移動してから図面をクリックする
## Expect
「マクロを挿入できませんでした」という通知が表示され、仮表示は残る

## Step
`Esc` キーを使う
## Expect
配置が終了し、図面は変わらない
