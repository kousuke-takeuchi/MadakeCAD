---
id: TC-SHEET-021
title: シートが1枚だけのときは移動と削除を選択できない
objective: 選択できない項目と理由の表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/organize-sheets
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
シートのタブを右クリックし、［削除］にポインタを重ねる
## Expect
［左へ移動］［右へ移動］［削除］を選択できず、「最後のシートは削除できません。」と表示される
