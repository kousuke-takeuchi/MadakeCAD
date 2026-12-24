---
id: TC-MACRO-004
title: マクロを挿入すると参照記号が振り直される
objective: 挿入したマクロの参照記号が既存の番号と重複しないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/macros/insert
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- マクロ「自己保持回路」が保存されている

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［マクロ］タブで「自己保持回路」を選択する
## Expect
プレビューが表示される

## Step
［配置 (R=回転 / Tab=バリアント)］をクリックし、シートの空いている位置をクリックする
## Expect
回路が配置され、リレーのコイルと接点が両方とも K2、押しボタンが PB5 と PB6 になる

## Step
Esc キーで配置を終了する
## Expect
カーソルの回路の表示がなくなる

## Step
Ctrl+Z（macOSは Cmd+Z）で元に戻す
## Expect
挿入した回路が全て削除される
