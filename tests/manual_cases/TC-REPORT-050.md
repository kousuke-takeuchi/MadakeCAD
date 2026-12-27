---
id: TC-REPORT-050
title: 負荷・電圧降下一覧を書き出す
objective: 負荷ごとの電流と電圧降下の一覧を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/load-table
---
# Setup
- 新しいプロジェクトを開いている
- 直流電源（値 DC24V）、ヒューズ F1（値 10A）、ランプ PL1（値 0.1A）を直列に配線し、ランプの反対側を直流電源の−側に配線している
- すべての電線の長さに1mを入力し、ngspiceを使える

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［帳票:］で［負荷・電圧降下一覧］を選択して、CSVで［生成］する
## Expect
PL1の行に、電源方式「直流」、計算電流、負荷の電圧、電圧降下が出力され、「電圧降下の判定」は「適合」になる
