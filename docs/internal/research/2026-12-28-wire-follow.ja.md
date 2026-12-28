# 移動した部品に追従する配線

日付: 2026-12-28 · 英語: [2026-12-28-wire-follow.md](2026-12-28-wire-follow.md)

## 目的

部品を横へ動かすと、並んだ配線の横の区間がすべて同じ高さになり、3相が1本の線に重なっていた。既存の製品が移動中の配線を
どう扱うかと、MadakeCADで使う規則を記録する。

読み方:

- 「閲覧」はページを開いて読んだもの。「検索結果の抜粋」は検索結果に表示された抜粋だけを読んだもの。
- 「未確認」は、読んだ資料に書かれていないこと。誤りという意味ではない。

## ほかの製品

| 製品 | 資料に書かれていること | 出典 |
|---|---|---|
| AutoCAD Electrical | *Scoot*は、部品をつながった配線に沿って滑らせ、配線は付いたままになる。配線の区間を選ぶと、ラング全体が動く。直角の配線で押さえられた部品は動かない。*Align*はつながった配線を調整する。*Move Component*は配線を切り、新しい位置でつなぎ直し、元の隙間を閉じる。動かした配線が重なる場合の扱いは未確認。 | [About Manipulating Components](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Electrical/files/GUID-0DDFCF6F-0525-418B-B58E-D578610F506C.htm) (閲覧) |
| AutoCAD Electrical | *Stretch Wire*は、配線の端をいちばん近い接続先まで伸ばす。 | [To Work With Manipulating Wires](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-E0D01568-B099-412C-A21F-476ECF35C58F.htm) (検索結果の抜粋) |
| EPLAN | *Smart connect*では、部品を動かしても接続が保たれ、マウスのボタンを離すと自動接続線が描き直される。場所が狭いときは、切り取りと貼り付けで中断点になる。角のシンボルが挿入されるかは未確認。 | [Smart connect](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/connectionbrowsergui_h_smartconnecting.htm) (閲覧) |
| EPLAN | 自動接続線は、水平か垂直に向かい合う接続点の間に引かれる。経路は接続シンボルで決まる。 | [Autoconnecting](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/Glossary_o_autoconnecting.htm) (検索結果の抜粋) |
| KiCad | *Drag*は配線を付けたまま動かし、*Move*は離す。配線を90度に限定できる。つながるのは端だけで、交差はつながらない。並んだ配線がドラッグ中にどう曲がるかは未確認。 | [Schematic editor 9.0](https://docs.kicad.org/9.0/en/eeschema/eeschema.html) (前半を閲覧) |
| KiCad | ドラッグした配線がほかの配線に重なると、意図しない接続点ができるという利用者の報告がある。 | [Issue 16364](https://gitlab.com/kicad/code/kicad/-/issues/16364)、[Issue 16834](https://gitlab.com/kicad/code/kicad/-/issues/16834) (検索結果の抜粋) |
| SOLIDWORKS Electrical | *Stretch*は配線を付けたまま動かし、*Move*は離す。新しい曲がりと重なりの扱いは未確認。 | [Stretch vs. Move, Hawkridge Systems](https://hawkridgesys.com/blog/solidworks-electrical-stretch-vs-move-commands) (閲覧、第三者の記事) |

ここから決めたこと:

- 移動しても接続を保つのは標準的な動作で、MadakeCADもすでにそうなっている。
- 並んだ配線が場所をどう分け合うかを説明した資料は無かった。下の規則はMadakeCAD独自のもの。
- 移動によって、意図しない接続ができてはならない。

## 規則

部品の1つの側ごとに配線を決める (同じ部品の同じ側から出る配線を1つの束とする)。

1. **良い形は保つ。** 最初の形は従来と同じで、すでにある角は滑り、まっすぐな線には曲がりが1組付く。次の条件をすべて満たせば
   そのまま使う。別のネットのピン・接続点・ラベル・配線の端に触れない。別のネットの線に重ならない。別のネットの平行な線から
   2.5 mm以上離れている。束の中に新しい交差を作らない。部品の内側からピンに入らない。部品の上を通らない。
2. **グリッド単位でずらす。** だめなら、横の区間を2.5 mm単位でずらす。それでも足りなければ、端の近くでよける形と、部品の外側を
   回る形を試す。費用が最も小さい形を選ぶ。配線は束の真ん中から外側へ向かって決め、次に片側から、最後に反対側から詰める。
   すべての配線が条件を満たした最初の順番を使う。結果は入れ子の階段になり、向きは移動の向きに合う。
3. **場所が無いとき。** 最も害の少ない形を使う。別のネットに触れることを最も重く数えるので、つながるくらいなら重なったまま残す。
   回り道は、最初の形より30 mmに部品の大きさを足した長さまで。直角の形ではどうしても別のネットに触れる場合は、斜めの線にする。
   重なりは検証が`erc.wire_overlap`として知らせる。

移動でできた輪と出っ張りは取り除く。そのため、動かして戻すと、多くの場合は元の形に戻る。枝分かれの印だった接続点は、枝分かれが
無くなると削除する。1回の移動で試す形は40,000個まで。時間ではなく個数で決めるので、どのコンピュータでも同じ結果になる。

## 実装した場所

| 場所 | 使う操作 |
|---|---|
| `src/tools/connectedTransform.ts`、`src/tools/wireLanes.ts` | ドラッグ中の表示、確定、矢印キー、回転、反転、プロパティの回転 |
| `src-tauri/crates/madake-base/src/transform.rs`、`wire_lanes.rs` | `transform_entities`: MCP、Link API、`madake exec` |

この2つは同じ手順の組になっている。`madake-core`のテストの`wire_follow_cases.json`に期待する形があり、両方のテストがそれを読む。
シートの整列 (`arrange`) は、独自の配線処理ですべての配線を引き直すので、この規則を使わない。
