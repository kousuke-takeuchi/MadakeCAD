---
id: TC-EDIT-051
title: シートにないネット名では引き直せない
objective: 入力の確認を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/reroute
---
# Setup
- 配線がある回路図シートを開いている

# Test
## Step
［配線の引き直し］を開き、［指定したネット］に「ZZZ」と入力する
## Expect
「ネット「ZZZ」は、このシートにありません。」と表示され、［引き直す］を選択できない
