---
id: TC-FILE-008
title: 新しい形式のファイルは開けない
objective: アプリより新しい形式のファイルが拒否され、表示中のプロジェクトが変わらないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/file/open-project
---
# Setup
- demo-conveyor.mdkproj のコピー newer.mdkproj をテキストエディターで開き、format_version の値を 9999 に変更して保存している
- demo-empty.mdkproj を開いている

# Test
## Step
［ホーム］タブの［開く...］をクリックし、newer.mdkproj を指定する
## Expect
ステータスバーに「OPEN」で始まるメッセージが表示され、demo-empty.mdkproj が表示されたままになる
