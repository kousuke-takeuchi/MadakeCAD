---
id: TC-PANEL-004
title: 未配置部品を盤に配置できる
objective: 一覧から選んだ部品が配置され一覧に表示されなくなることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/panel/place-parts
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートを表示している

# Test
## Step
［パネル］タブの［未配置部品］をクリックする
## Expect
一覧に X1 が表示される

## Step
X1 の行をクリックし、DINレールの上をクリックする
## Expect
X1 の外形がレールに沿って配置され、一覧に X1 が表示されなくなる
