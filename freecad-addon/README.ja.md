# MadakeCAD Link(FreeCADアドオン)

[English (canonical)](README.md)

起動中の**MadakeCAD**とLink API(`http://127.0.0.1:9310/api/v1`)で会話するFreeCAD 1.0+のワークベンチ。
マイルストーンM5-1(骨格): 接続設定・プロジェクト概要・図面編集にライブ追従するネットリストビュー。
部品対応付けと電線長の書き戻しはM5-2(`docs/internal/specs/m5-freecad.md`参照)。

## インストール

このフォルダをFreeCADの`Mod`ディレクトリへコピーまたはシンボリックリンクし、FreeCADを再起動する:

| OS | `Mod`ディレクトリ |
|---|---|
| Linux | `~/.local/share/FreeCAD/Mod/`(または`~/.FreeCAD/Mod/`) |
| macOS | `~/Library/Application Support/FreeCAD/Mod/` |
| Windows | `%APPDATA%\FreeCAD\Mod\` |

```bash
ln -s /path/to/MadakeCAD/freecad-addon ~/.local/share/FreeCAD/Mod/MadakeCADLink
```

FreeCADのAddon Managerへの登録はOSS公開(M6)のときに行う。

## 使い方

1. MadakeCADを起動する(起動中はLink APIが生きている)。
2. FreeCADでワークベンチ**MadakeCAD Link**を選ぶ。パネルが右側にドッキングする。
3. ポート(既定9310)を設定して**Connect**。状態行にプロジェクト名・revision・要素数が出て、表に選択中シートのネット(ネット名・線番・ラベル・`K1:A1, TB1:3`形式のピン・配線本数)が並ぶ。操作の結果は概要の下に表示し、次の操作、**Refresh**、**Connect**まで残る。
4. **Follow live**(既定ON)でMadakeCADのイベントストリームを購読し、表示中シートが変わると再読込する。**Refresh**で手動再読込。
5. **Parts**タブ(M5-2): 部品を選んで**Insert 3D model**(部品DBの`model_3d`にあるSTEP/IGES/BREPまたはFCStd。MadakeCADのプロパティの「3Dモデル」の行で登録)。オブジェクトに`madake_id`プロパティが付き、対応付けがMadakeCADに保存される。自分で置いたオブジェクトは**Link selected object**、解除は**Unlink**(オブジェクトの`madake_id`プロパティも削除するので、次の長さの書き戻しで再び対応付けられることはない)。
6. **Wires**タブ(M5-2): **Link selected route**でDraft Wire(形状を持つ任意のオブジェクト)を配線に対応付け、**Measure routes → write back lengths**で対応付け済み経路をすべて計測し、確認のうえMadakeCADへ書き戻す(出所`freecad`、書き戻し全体を1回の編集として送るので**undo1回**)。
7. **Create route stubs**(Wiresタブ、M5-3)は、対応付け済みの部品2つを結ぶ接続(端子から端子への電線1本)ごとに、直線を実経路の出発点として作る。経路は接続の鍵(`madake_connection`)を持ち、**Measure routes**はその接続に長さを書き込む(`set_connection_lengths`)。接続の一覧を持たない以前のMadakeCADでは、従来どおり配線ごとに`madake_id`付きで作る。以前作った経路もそのまま使える。部品がまだ同じ位置にあって線にできない配線はステータス行に名前を出す。**Netlist**タブでネットを選ぶと部品と経路が3Dビューで選択され、**Sync placements**(Partsタブ)は対応付け済みオブジェクトの配置をMadakeCADへ書き戻す(盤レイアウト用。undo1回。Z軸まわりの回転だけを保存し、他軸に傾いたオブジェクトは0°で保存して報告する)。

## 構成

- `InitGui.py` — ワークベンチ登録(ツールバー/メニューに「MadakeCAD Link panel」「Refresh」)
- `madakecad_link/client.py` — Link APIクライアント(REST+SSE、標準ライブラリのみ)
- `madakecad_link/model.py`・`events.py`・`settings.py`・`linking.py`・`routes.py` — 純粋な補助関数(ネットリスト行・ライブ追従・ポート・部品/配線行と対応付け/書き戻しコマンド)。FreeCAD無しで単体テスト
- `madakecad_link/panel.py`・`commands.py` — Qtパネルとコマンド(FreeCAD内でのみ動く)
- `tests/` — `python3 -m unittest discover -s freecad-addon/tests`(CIでも実行。各テストは`docs/13-specification.md`の仕様項目になる)

FreeCADからの書き込みは必ず`POST /api/v1/commands`=MadakeCADのCommandエンジンを通る(アドオンは図面モデルに直接触らない)。
