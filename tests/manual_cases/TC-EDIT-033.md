---
id: TC-EDIT-033
title: 文字のプロパティを変更できる
objective: 文字高、色、回転の変更と元に戻す操作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/text
---
# Setup
- demo-empty.mdkproj を開いている
- 文字を1個配置している

# Test
## Step
文字を選択する
## Expect
［プロパティ］に［文字］、［文字高］、［色］、［回転］が表示され、［文字高］が 3.5、［色］が［標準］である

## Step
［文字高］を 5 に変更して `Enter` キーを押し、［回転］で 90° を選ぶ
## Expect
文字が大きくなり、90度回転する

## Step
元に戻すを2回実行する
## Expect
文字高が 3.5、回転が 0° に戻る
