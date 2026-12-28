---
id: TC-WIRE-050
title: 空白の名前と交差部分を拒否し、ダブルクリックで名前を変更できる
objective: ネットラベルの入力の誤りと変更を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/net-label
---
# Setup
- demo-empty.mdkproj を開いている
- 接続されないまま十字に交差する2本の配線を引いている

# Test
## Step
［ネットラベル］をクリックし、交差部分をクリックする
## Expect
入力欄は表示されず、交差部分に配置できないことが表示される

## Step
配線の端をクリックし、空白だけを入力して `Enter` キーを押す
## Expect
［ネット名を入力してください。］と表示され、何も配置されない

## Step
「P24」と入力して `Enter` キーを押し、`Esc` キーを押して終了する
## Expect
配線の端にネットラベル「P24」が表示され、［選択］の状態になる

## Step
ネットラベルをダブルクリックし、「N24」に変更して `Enter` キーを押す
## Expect
名前が「N24」になり、元に戻す1回で「P24」に戻る
