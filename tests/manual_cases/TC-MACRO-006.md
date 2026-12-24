---
id: TC-MACRO-006
title: ファイルを削除するとマクロが一覧に表示されなくなる
objective: マクロのファイルを削除すると一覧に表示されなくなることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/macros/delete
---
# Setup
- demo-empty.mdkproj を開いている
- 削除の確認用にマクロ「削除確認」を保存している

# Test
## Step
ファイル管理アプリで、MadakeCAD/macros フォルダにある name_ja が「削除確認」の json ファイルを削除する
## Expect
ファイルがフォルダからなくなる

## Step
［回路図］タブの［部品挿入］をクリックし、［マクロ］タブを選択する
## Expect
「削除確認」が表示されない
