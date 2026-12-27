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
［新しい形式への変換］の画面が表示され、［要確認］の項目に K1 の番号の変更が示される。［OK］で閉じる

## Step
図面を保存し、フォルダを確認する
## Expect
同じフォルダに `relay.v36.mdkproj.bak` がある

## Step
保存した図面を開き直す
## Expect
［新しい形式への変換］の画面は表示されない
