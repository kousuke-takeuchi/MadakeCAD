---
id: TC-FILE-009
title: 見つからないファイルは最近使ったファイルから削除される
objective: 削除済みのファイルを一覧から開くと、一覧から外れることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/file/recent-files
---
# Setup
- demo-conveyor.mdkproj のコピー gone.mdkproj を一度開き、その後 demo-conveyor.mdkproj を開いている
- OSの操作で gone.mdkproj を削除している

# Test
## Step
［ホーム］タブの［最近使ったファイル］で gone.mdkproj をクリックする
## Expect
ステータスバーに「OPEN」で始まるメッセージが表示され、gone.mdkproj が一覧から削除される
