---
id: TC-SIM-003
title: ngspiceがないときは案内が表示される
objective: ngspice未導入時のエラー表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/run
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされていない端末を使う。環境変数 MADAKE_NGSPICE は指定していない

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
「計算できませんでした」と、「ngspiceが見つかりません。導入してください」で始まるメッセージが表示される
