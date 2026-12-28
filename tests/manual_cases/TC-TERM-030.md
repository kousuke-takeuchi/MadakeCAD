---
id: TC-TERM-030
title: 端子番号を変更した端子台を極の番号で分けられる
objective: 入力する番号と新しいシンボルの端子番号の対応がダイアログに表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/split-strip
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(4極) TB1 を配置し、端子番号を 11、12、13、14 に変更している
- 端子台エディタで TB1 を表示している

# Test
## Step
［シンボルを分ける...］をクリックする
## Expect
［新しいシンボルに描く端子:］に 3-4 が入力され、「端子番号を変更した端子台は、極の番号で分けます。新しいシンボルの端子番号は 13, 14 です。」が表示される

## Step
［配置］をクリックし、図面の空いた位置をクリックする
## Expect
端子番号13と14のシンボルが追加され、元のシンボルに端子番号11と12が残る
