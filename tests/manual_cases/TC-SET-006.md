---
id: TC-SET-006
title: 未保存の編集がある状態で更新すると確認が表示される
objective: 更新の前に未保存の編集が失われないよう確認されることを確認する
priority: high
platforms: [macos, windows]
howto: how-to/settings/update
---
# Setup
- 公開中の最新版より古い配布版を起動している
- demo-conveyor.mdkproj を開き、シンボルを1つ削除して保存していない

# Test
## Step
設定の［一般］で［今すぐ確認］をクリックする
## Expect
［更新して再起動］が表示される

## Step
［更新して再起動］をクリックする
## Expect
「未保存の変更は失われます。更新して再起動しますか?」と表示される

## Step
［No］（Windowsでは［いいえ］）をクリックする
## Expect
アプリは再起動せず、編集内容が表示されたままになる
