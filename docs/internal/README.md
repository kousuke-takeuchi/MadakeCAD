# 内部資料(開発用)

エージェント/コントリビュータが開発するための内部ドキュメント。公開用ドキュメント(初見者向け・連番)は[`docs/`直下](../01-overview.md)、目次は[README](../../README.md)。

| ドキュメント | 内容 |
|---|---|
| [requirements.md](requirements.md) | 要件定義書: ビジョン5本柱(G1-G5)・マイルストーン(M1-M6)・機能/非機能要件・設計原則 |
| [architecture.md](architecture.md) | システム設計書: 構成図・ファイルマップ・データフロー・状態遷移・**変更レシピ** |
| [data-model.md](data-model.md) | データ設計書: ドキュメントモデル・部品DB ER図・派生データ |
| [tech-stack.md](tech-stack.md) | 技術スタック: バージョン・選定理由・不採用判断 |
| [design-system.md](design-system.md) | デザインシステム: UIトークン・コンポーネント規約・操作規約(ビジュアルの正は`design/opendesign/`) |
| [feature-inventory.md](feature-inventory.md) | 機能インベントリ: 実装済み/未実装の棚卸し |
| [specs/](specs/README.md) | 機能仕様集: M2〜M6の詳細仕様+[ギャップ分析](specs/gap-analysis.md)(ACADE/EPLAN比較) |
| [release-audit.md](release-audit.md) | OSS公開前監査(M6): 機密スキャン結果・第三者権利レビュー・公開方法の推奨 |
| [release-runbook.md](release-runbook.md) | OSS公開 手順書(M6): ユーザーが手で行う公開手順(機密の最終確認→可視性→トピック→タグ→配布物→初動)。**実行はしていない** |
| [releases/](releases/) | リリースノートの原稿(バージョンごと、日本語と英語) |
| [../../tools/site/README.md](../../tools/site/README.md) | 公開サイト(GitHub Pages): 文章と見た目の場所、ビルド、公開の手順 |
| [third-party-licenses.md](third-party-licenses.md) | 依存ライセンス一覧(`scripts/gen_licenses.py`で機械生成) |
| [research/](research/) | 調査の記録(日付順): 参考製品のヘルプ、規格、サイトの調べた結果と決定。最新は[ランディングページとREADME](research/2026-12-29-landing-and-readme.ja.md) |
| [../superpowers/specs/](../superpowers/specs/2026-08-20-madakecad-design.md) | マスタースペック: アーキテクチャ設計判断の記録 |
| [../superpowers/plans/](../superpowers/plans/) | 実装プラン(日付順、TDDステップ・進捗付き) |
| `../references/` | 開発方針の原点・参考図面(社外秘のためgit管理外) |

進行方針(2026-08-21決定): **機能仕様 → 全体デザイン(Pencil) → 実装計画 → 順次実装**。ドキュメントは英語が正本のルール(CLAUDE.md)だが、内部資料は段階的に移行中(現状は日本語が正)。
