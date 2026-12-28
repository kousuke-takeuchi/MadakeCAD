---
id: TC-SYM-011
title: サーマルリレーを1台にする
objective: ヒータと接点が1台になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/thermal-relay
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［サーマルリレー ヒータ(3極)］を配置する
## Expect
参照記号「F1」が付く

## Step
［回路図］タブの［部品挿入］をクリックし、［サーマルリレー接点(b接点)］を配置し、参照記号を「F1」に変更して［適用］をクリックする
## Expect
端子番号「95」「96」の接点が「F1」になる

## Step
図面の検証を実行し、部品表を表示する
## Expect
参照記号の重複は指摘されず、F1は1行になる
