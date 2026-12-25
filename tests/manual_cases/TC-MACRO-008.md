---
id: TC-MACRO-008
title: 反転は次の配置に引き継がれない
objective: 配置をやり直した場合の向きを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/macros/insert
---
# Setup
- demo-conveyor.mdkproj を開いている
- マクロ「自己保持回路」が保存されている
- 「制御回路」シートを表示している

# Test
## Step
［部品挿入］の［マクロ］タブで「自己保持回路」を選択し、［配置 (R=回転 / Tab=バリアント)］をクリックする。`X` キーを使い、`Esc` キーを使う
## Expect
配置が終了し、図面は変わらない

## Step
もう一度「自己保持回路」の配置を開始する
## Expect
仮表示は反転していない
