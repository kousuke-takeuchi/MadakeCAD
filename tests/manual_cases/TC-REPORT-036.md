---
id: TC-REPORT-036
title: 分けて描いた電磁接触器と遮断器を、部品表で1台と数える
objective: デバイスごとの数量と、補助接点のある遮断器の扱いを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/bom
---
# Setup
- 新しいプロジェクトの回路図シートに、電磁接触器の主接点、リレーコイル、リレー接点(a接点) を参照記号 K1 で配置している
- 同じシートに、3極の配線用遮断器とリレー接点(a接点) を参照記号 Q1 で配置している

# Test
## Step
［レポート］タブの［部品表 (BOM)］で部品表を生成する
## Expect
K1とQ1の行の数量がそれぞれ1になる
## Step
検証を実行する
## Expect
Q1の「接点に対応するコイルがありません」と「参照記号が重複しています。」は表示されない
