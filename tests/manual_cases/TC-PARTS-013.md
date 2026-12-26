---
id: TC-PARTS-013
title: 以前のバージョンの図面を開くと端子番号の変更が通知される
objective: 形式36の図面を開いたときに、番号の変わったリレーが通知され、変換前のファイルが残ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/parts/contact-terminals
---
# Setup
- リポジトリの `src-tauri/crates/madake-base/tests/fixtures/before-device-functions.mdkproj` を、書き込みできるフォルダに `relay.mdkproj` という名前でコピーしている

# Test
## Step
［ホーム］タブの［開く...］から `relay.mdkproj` を開く
## Expect
「ファイルを現在の形式に変換しました」という通知が表示され、K1 の番号の変更が示される

## Step
図面を保存し、フォルダを確認する
## Expect
同じフォルダに `relay.v36.mdkproj.bak` がある

## Step
保存した図面を開き直す
## Expect
変換の通知は表示されない
