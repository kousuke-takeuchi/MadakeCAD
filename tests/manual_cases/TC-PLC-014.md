---
id: TC-PLC-014
title: 生成したI/O図面に会社名、図番、型番が入る
objective: 生成したシートの表題欄と、モジュールの型番を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/plc/generate-drawing
---
# Setup
- 新しいプロジェクトを作成し、シートは1枚である
- ［プロジェクト情報］で、［会社名］に「サンプル電機」、［図番］に「SMP-900」を保存している
- 「PLC入力モジュール(16点)」を1つ配置し、［型番/値］を「SAMPLE-DI16」にして適用している。参照記号は PLC1 である

# Test
## Step
［レポート］タブの［I/O図面を生成］をクリックし、［生成］をクリックする
## Expect
「PLC PLC1」のシートが追加される

## Step
割付表を閉じ、追加されたシートの表題欄を確認する
## Expect
図番に「SMP-900」、会社名に「サンプル電機」が表示される。品名は「PLC I/O PLC1」である

## Step
モジュールの上の文字を確認する
## Expect
「PLC1」と「SAMPLE-DI16」が表示される

## Step
1段目の配線の上を確認する
## Expect
アドレスは、母線の名前「P24」にも配線にも重ならない
