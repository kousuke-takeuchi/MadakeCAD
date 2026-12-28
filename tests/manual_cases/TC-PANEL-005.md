---
id: TC-PANEL-005
title: 配置中にRキーで向きを変えられる
objective: 配置中の部品が90度回転することを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/place-parts
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートを表示している

# Test
## Step
［未配置部品］の一覧で X1 の行をクリックする
## Expect
X1 の外形がカーソルに表示される

## Step
R キーで向きを切り替えてから盤面をクリックする
## Expect
幅と高さが入れ替わった向きで配置される

## Step
別の部品の行をクリックし、DINレールと同じ高さで、レールの左右の端より外側の位置をクリックする
## Expect
部品はDINレールの高さに合わず、クリックした位置に配置される
