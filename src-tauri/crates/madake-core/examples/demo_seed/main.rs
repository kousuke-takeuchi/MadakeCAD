//! 手動テストケース用のデモデータを作る: `scripts/seed-demo.sh [--app-data] [<出力先>]`。

mod seed;

use std::path::PathBuf;

const USAGE: &str = "usage: demo_seed [--app-data] [<output dir>]  (default: ~/madakecad-demo)";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app_data = false;
    let mut dir: Option<PathBuf> = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--app-data" => app_data = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            a if a.starts_with('-') || dir.is_some() => return Err(format!("unknown argument {a}\n{USAGE}").into()),
            a => dir = Some(a.into()),
        }
    }
    let dir = match dir {
        Some(d) => d,
        None => dirs::home_dir().ok_or("home directory not found")?.join("madakecad-demo"),
    };
    for path in seed::write_files(&dir)? {
        println!("作成しました: {}", path.display());
    }
    if app_data {
        let db = madake_core::parts::default_db_path();
        let macros = madake_core::macros::user_dir().ok_or("home directory not found")?;
        let skipped = seed::write_app_data(&db, &macros)?;
        println!("部品DB: {}", db.display());
        println!("マクロのフォルダ: {}", macros.display());
        for line in &skipped {
            println!("{line}");
        }
        if !skipped.is_empty() {
            std::process::exit(2);
        }
    }
    Ok(())
}
