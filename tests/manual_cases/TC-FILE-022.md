---
id: TC-FILE-022
title: 旧形式のファイルを開くと変換の一覧が1回表示される
objective: 要確認と変更の一覧、コピー、残すファイル名、メッセージの一覧への記録を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/open-project
---
# Setup
- リポジトリの `src-tauri/crates/madake-base/tests/fixtures/before-device-functions.mdkproj` を、書き込みできるフォルダに `relay.mdkproj` という名前でコピーしている

# Test
## Step
［ホーム］タブの［開く...］から `relay.mdkproj` を開く
## Expect
［新しい形式への変換］の画面が表示される。「要確認」で始まる件数と一覧が表示され、「relay.v36.mdkproj.bak」に残すことが表示される

## Step
［一覧をコピー］をクリックし、テキストエディタに貼り付ける
## Expect
区分と内容が1行ずつ貼り付けられる

## Step
［OK］をクリックし、ステータスバーの［メッセージを表示］をクリックする
## Expect
画面が閉じ、メッセージの一覧に同じ内容がある

## Step
図面を保存し、フォルダを確認する
## Expect
同じフォルダに `relay.v36.mdkproj.bak` がある
