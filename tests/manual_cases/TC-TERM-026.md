---
id: TC-TERM-026
title: 分ける端子の指定の誤りと中止で図面が変わらない
objective: 指定の誤りがダイアログに表示され、Escで中止してもシンボルが変わらないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/split-strip
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(8極) TB1 を配置している
- 端子台エディタで TB1 を表示している

# Test
## Step
［シンボルを分ける...］をクリックし、［新しいシンボルに描く端子:］に 9-12 と入力する
## Expect
「端子 9 から 12 は、このシンボルにありません。1 から 8 の端子を入力してください。」が表示され、［配置］を選択できない

## Step
1-8 と入力する
## Expect
「すべての端子は指定できません。1 つ以上の端子を残してください。」が表示される

## Step
abc と入力する
## Expect
「端子は「5-8」か「1-4,9」の形式で入力してください。」が表示される

## Step
5-8 と入力して［配置］をクリックし、Esc を押す
## Expect
配置が中止され、TB1 は端子1から8の1つのシンボルのまま残る
