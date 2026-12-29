# madakeコマンドで図面を確認する

`madake` コマンドをインストールし、起動中のプロジェクトの内容と検証結果を確認します。

:::{admonition} 前提
:class: prereq
1. MadakeCADをインストールしていること。
2. MadakeCADを起動し、プロジェクトを開いていること。
:::

:::{div} flow
- コマンドをインストール
- 接続を確認
- 図面を検証
- 帳票を書き出し
:::

## インストール

配布版のインストーラーは、`madake` コマンドをアプリと一緒にインストールします。インストール先は次のとおりです。

| OS | `madake` コマンドの場所 |
|---|---|
| macOS | `/Applications/MadakeCAD.app/Contents/MacOS/madake` |
| Windows | MadakeCADのインストール先フォルダの `madake.exe` |
| Linux（`.deb`、`.rpm`） | `/usr/bin/madake` |

macOSとWindowsでは、この場所はコマンドの検索先（PATH）に含まれません。場所を含めて入力するか、PATHに追加します。
`.AppImage` では、`madake` コマンドを直接実行できるかどうかは未確認です。WindowsとLinuxでの配置は、実機では未確認です。

:::{div} steps
1. ターミナルで、次のコマンドを実行します（macOSの例）。

   ```bash
   /Applications/MadakeCAD.app/Contents/MacOS/madake --version
   ```
:::

:::{admonition} 結果
:class: result
`madake 0.6.0` のように、コマンド名とバージョンが表示されます。
:::

### ソースコードからインストールする

お使いのバージョンに `madake` コマンドが含まれない場合や、開発中のバージョンを使う場合は、ソースコードからインストールします。Rustの開発環境（`cargo`）が必要です。

:::{div} steps
1. ターミナルで、ソースコードの `src-tauri` フォルダへ移動します。
2. 次のコマンドを実行します。

   ```bash
   cargo install --path crates/madake-cli
   ```

3. 次のコマンドでバージョンを確認します。

   ```bash
   madake --version
   ```
:::

## 最初の操作

:::{div} steps
1. 接続を確認します。

   ```bash
   madake status
   ```

2. 図面を検証します。

   ```bash
   madake verify
   ```

3. 部品表をCSVファイルに書き出します。相対パスを指定すると、コマンドを実行したフォルダに書き出します。

   ```bash
   madake export bom ~/madakecad-demo/bom.csv
   ```
:::

:::{admonition} 結果
:class: result
`madake status` は、接続先、プロジェクト名、保存先のファイル、未保存の変更の有無、シート名などを表示します。
`madake verify` は、エラー、警告、情報の件数と内容、電気検証の状態を表示します。
`madake export bom` は、書き出し先と行数を表示します。
:::

## 共通のオプション

どのサブコマンド（`madake` の後に指定する操作名）でも指定できます。

| オプション | 既定値 | 内容 |
|---|---|---|
| `--port <番号>` | 9310 | アプリが接続を受け付けるポートを指定します。 |
| `--json` | なし | 整形せず、JSONで出力します。スクリプトで結果を読み取る場合に使います。 |
| `--lang <言語>` | `ja` | 表示と書き出すファイルの言語を指定します。英語にする場合は `en` を指定します。 |
| `--help` | なし | 使い方を表示します。 |

## 図面の内容を調べる

| 目的 | コマンド |
|---|---|
| シート一覧とシートIDを表示する | `madake project` |
| ネット（電気的につながった一続き）の一覧を表示する | `madake netlist` |
| 図面を検証する | `madake verify` |
| 部品DBを検索する | `madake parts DEMO` |
| 端子台の一覧を表示する | `madake terminals` |

シートIDは、シートを区別する長い英数字です。`--sheet` オプションに指定します。
`madake netlist` は、`--sheet` を省略すると先頭のシートが対象です。`madake verify` は、省略すると全シートが対象です。

`madake verify` は、エラーが見つかっても終了コード（コマンドの成否を示す数値）が0です。

## アプリが起動していない場合

`--lang en` を指定すると、結果は英語で表示されます。

次のメッセージが表示され、終了コードは1になります。アプリを起動してから、もう一度実行してください。

```text
madake: MadakeCADアプリが起動していません (127.0.0.1:9310 に接続できませんでした)。
アプリを起動してから再実行してください。別ポートで起動している場合は --port を指定します。
```

すべてのオプションは {doc}`/reference/cli-commands` にまとめています。

## テストケース

```{testcase-links} TC-CLI-001 TC-CLI-002 TC-CLI-003 TC-CLI-004 TC-CLI-005 TC-CLI-006 TC-CLI-007 TC-CLI-030 TC-CLI-034 TC-CLI-041
```
