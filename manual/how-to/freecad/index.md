# FreeCAD連携

FreeCADのワークベンチ「MadakeCAD Link」で、起動中のMadakeCADと部品、配線、配置を対応付けます。
FreeCAD 1.0以降を使います。
［MadakeCAD Link］パネルの表示は英語です。確認の画面の［はい］などのボタンは、FreeCADの表示言語に従います。

```{toctree}
:maxdepth: 1

install-addon
connect
link-parts
route-wires
write-back-lengths
sync-placements
check-in-madakecad
```

## できること

| 機能 | 状態 |
|---|---|
| ネットの一覧の表示と、MadakeCADの編集への追従 | 利用できます |
| 部品の3Dモデルの挿入と対応付け | 利用できます |
| 経路の下書きの作成と対応付け | 利用できます。下書きは2点を結ぶ直線です |
| 実測した電線の長さの書き戻し | 利用できます |
| 配置の書き戻し | 利用できます |
| 配線経路の自動の作成 | ありません。経路はFreeCADで手作業で編集します |
| FreeCADから図面の部品や配線を追加、削除 | ありません |
| FreeCADのAddon Managerからのインストール | ありません |

電気の情報（参照記号、型番、接続）はMadakeCADで編集します。
3Dの形状、配置、経路はFreeCADで編集します。
同期は、どれもボタンを操作したときに行います。
