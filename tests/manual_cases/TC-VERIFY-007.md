---
id: TC-VERIFY-007
title: 情報だけの場合は問題なしになる
objective: 情報の指摘だけのときに「問題はありません」と表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/verify/read-results
---
# Setup
- demo-empty.mdkproj を開いている
- ［部品挿入］から［コネクタ(N極)］（極数は2）を2つ配置し（J1、J2）、同じ番号のピンどうしを2本の配線で接続している
- J1 を選択し、［嵌合相手］に「J2」を入力して［適用］をクリックしている。J2 の［嵌合相手］は空のままにしている

# Test
## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
「嵌合相手の指定が片側だけです。」の情報の行が表示される

## Step
帯の表示を確認する
## Expect
「問題はありません」が表示される
