---
id: TC-EDIT-001
title: ドラッグの向きで範囲選択の対象が変わる
objective: 左から右と右から左の範囲選択の違いを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
何もない所から左から右へドラッグし、L1 の一部だけを枠に含める
## Expect
L1 は選択されない

## Step
何もない所から右から左へドラッグし、L1 の一部だけを枠に含める
## Expect
ドラッグ中の枠は破線で表示され、L1 が選択される
