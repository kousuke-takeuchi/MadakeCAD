---
id: TC-SIM-041
title: シミュレーションの右クリックメニューを閉じる
objective: 項目を選択しない場合に、Esc キーと画面のどの場所のクリックでもメニューが閉じることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/operate
---
# Setup
- demo-conveyor.mdkproj を開いている
- ngspice がインストールされている
- ［回路図］タブの［シミュレーション］をクリックし、シミュレーションのパネルを開いている

# Test
## Step
図面の押しボタンを右クリックし、`Esc` キーを押す
## Expect
メニューだけが閉じる。［条件］の内容は変わらない

## Step
図面の押しボタンを右クリックし、リボンの何もない所をクリックする
## Expect
メニューが閉じる

## Step
図面の表示範囲の下端に近い電線を右クリックする
## Expect
メニューの項目がすべて表示される。下のパネルに隠れない
