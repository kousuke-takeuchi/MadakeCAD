---
id: TC-PANEL-008
title: 部品に銘板を付けられる
objective: 部品をクリックして入力した銘板が部品の下に配置されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/nameplate
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートを表示している

# Test
## Step
［パネル］タブの［銘板］をクリックし、K1 の外形をクリックする
## Expect
タイトルに「銘板の挿入」と K1 が表示される画面が開く

## Step
［1行目］に「運転リレー」と入力し、［挿入］をクリックする
## Expect
K1 の下に「運転リレー」の銘板が表示される
