---
id: TC-FILE-004
title: 上書き保存すると1つ前の内容がバックアップファイルに保存される
objective: 上書き保存でバックアップファイルが作成されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj のコピー save-test.mdkproj を開いている
- 同じフォルダに save-test.mdkproj.bak がない

# Test
## Step
「制御回路」シートでシンボルを1つ削除し、［ホーム］タブの［保存］をクリックする
## Expect
タイトルの「*」の表示がなくなり、同じフォルダに save-test.mdkproj.bak が作成される

## Step
save-test.mdkproj.bak をコピーして before.mdkproj に名前を変更し、開く
## Expect
削除したシンボルが表示される
