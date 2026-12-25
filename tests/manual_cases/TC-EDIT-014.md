---
id: TC-EDIT-014
title: 検索結果から移動すると非表示の種類が表示に戻る
objective: 移動先が非表示の場合の動作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/view-classes
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ［表示］タブで［シンボル］を非表示にしている

# Test
## Step
`Ctrl+F`（macOSは `Cmd+F`）を使い、「L1」を検索して `Enter` キーを使う
## Expect
シンボルが表示に戻り、L1 が選択される
