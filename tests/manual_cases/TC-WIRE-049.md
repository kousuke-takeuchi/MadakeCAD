---
id: TC-WIRE-049
title: ネットラベルを続けて配置して同じ名前のネットがつながる
objective: 配置、日本語入力、同じ名前の接続を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/net-label
---
# Setup
- demo-empty.mdkproj を開いている
- 離れた位置に2本の配線を引いている

# Test
## Step
［ネットラベル］をクリックし、1本目の配線をクリックする
## Expect
入力欄が表示される

## Step
日本語入力で「運転」と入力し、変換を `Enter` キーで確定する
## Expect
入力欄は開いたままで、ネットラベルは配置されない

## Step
`Enter` キーをもう一度押す
## Expect
ネットラベル「運転」が配置される

## Step
2本目の配線をクリックし、「運転」と入力して `Enter` キーを押し、ネット名で検索する
## Expect
2本の配線が同じネットとして扱われる
