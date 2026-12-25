---
id: TC-SYM-004
title: Esc キーで配置を中止できる
objective: 配置前の中止を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/symbols/place
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［部品挿入］で［ランプ］を選択し、図面をクリックせずに `Esc` キーを使う
## Expect
仮表示が消え、ランプは配置されない
