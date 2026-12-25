---
id: TC-EDIT-015
title: 非表示の切り替えは書き出しに反映されない
objective: 画面の表示だけが変わることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/editing/view-classes
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ［表示］タブで［配線］を非表示にしている

# Test
## Step
［読み込み/書き出し］タブで「制御回路」シートをSVGに書き出し、そのファイルを開く
## Expect
配線が含まれている
