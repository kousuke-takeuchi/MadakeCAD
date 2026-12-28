---
id: TC-SYM-012
title: サーマルリレーが動作した状態
objective: 接点の操作で95-96と97-98が切り替わることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/symbols/thermal-relay
---
# Setup
- ［モータ起動回路］のテンプレートを挿入している

# Test
## Step
図面の検証を実行する
## Expect
エラーと警告がない

## Step
シミュレーションを表示し、PB1を右クリックして［操作した状態にする］を選択する
## Expect
コイルKM1に電流が流れる

## Step
F1のヒータを右クリックし、［操作した状態にする］を選択する
## Expect
F1の接点が開き、コイルKM1に電流が流れない
