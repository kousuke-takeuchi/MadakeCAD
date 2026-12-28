---
id: TC-SYM-009
title: タイマのコイルと接点を1台にする
objective: 同じ参照記号のコイルと限時接点が1台になり、端子番号が分かれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/timer
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［タイマコイル(限時動作)］を配置する
## Expect
参照記号「K1」が付く

## Step
［回路図］タブの［部品挿入］をクリックし、［限時動作接点(a接点)］を配置し、参照記号を「K1」に変更して［適用］をクリックする
## Expect
コイルの下の接点表に「17-18」が表示される

## Step
［リレー接点(a接点)］を配置し、参照記号を「K1」に変更して［適用］をクリックする
## Expect
接点表に「13-14」が追加され、限時接点の番号は変わらない

## Step
［元に戻す］を1回クリックする
## Expect
追加した接点の参照記号が元に戻り、接点表の行が減る
