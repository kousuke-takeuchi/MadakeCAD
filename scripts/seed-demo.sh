#!/bin/sh
# 手動テストケースが前提にするデモデータを作る (定義: tests/manual_cases/_demo/README.md)。
# アプリは起動していなくてよい。
#
#   scripts/seed-demo.sh [<出力先>]              ファイル一式 (既定の出力先: ~/madakecad-demo)
#   scripts/seed-demo.sh --app-data [<出力先>]   あわせて部品DBの3件とマクロ1件を登録する
#
# 登録先は MADAKE_PARTS_DB と MADAKE_USER_MACROS_PATH で差し替えられる。
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
PATH="$HOME/.cargo/bin:$PATH"
exec cargo run --quiet --manifest-path "$root/src-tauri/Cargo.toml" -p madake-core --example demo_seed -- "$@"
