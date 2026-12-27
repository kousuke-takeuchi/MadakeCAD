---
id: TC-EDIT-026
title: 参照記号を一覧で確認して振り直せる
objective: 振り直しの一覧、確定した番号の扱い、元に戻す操作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/reference
---
# Setup
- 新しいプロジェクトの回路図シートに、上から順に抵抗 R7、R3、R1 を配置している
- R1の［番号の確定］にチェックを入れている

# Test
## Step
［回路図］タブの［参照記号の振り直し］をクリックする
## Expect
一覧にR7は「R2」へ変更、R3は変更なし、R1は確定と表示される
## Step
R7の［変更後］に「R1」を入力する
## Expect
「R1 は確定した参照記号です。別の番号を入力してください。」と表示され、［振り直す］を実行できない
## Step
［変更後］を「R2」に戻し、［振り直す］をクリックする
## Expect
ダイアログが閉じ、参照記号が R2、R3、R1 になる
## Step
［元に戻す］を1回実行する
## Expect
参照記号が R7、R3、R1 に戻る
