---
id: TC-REPORT-051
title: 保護機器一覧を書き出す
objective: 保護機器ごとの定格と下流の電線の一覧を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/protection-table
---
# Setup
- 新しいプロジェクトを開いている
- 直流電源（値 DC24V）、ヒューズ F1（値 10A）、ランプ PL1（値 0.1A）を直列に配線し、ランプの反対側を直流電源の−側に配線している
- F1より下流の電線の太さを0.5sqにしている

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［帳票:］で［保護機器一覧］を選択して、CSVで［生成］する
## Expect
F1の行に、定格電流10、最小の太さ0.5、最小の許容電流5が出力され、「電線の判定」は「超過」、「遮断容量の判定」は「未判定」になる
