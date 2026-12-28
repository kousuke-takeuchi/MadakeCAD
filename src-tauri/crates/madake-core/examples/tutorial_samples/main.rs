//! 説明書の見本図面を作る: `cargo run -p madake-core --example tutorial_samples [-- [--png <dir>] [<出力先>]]`。
//! 出力先の既定は `manual/samples/`。`--png` は確認用の画像も書き出す。

mod samples;

use std::path::{Path, PathBuf};

fn main() -> samples::Result<()> {
    let mut args = std::env::args().skip(1);
    let (mut dir, mut png) = (None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--png" => png = Some(PathBuf::from(args.next().ok_or("--png needs a folder")?)),
            _ => dir = Some(PathBuf::from(arg)),
        }
    }
    for path in samples::write_all(&dir.unwrap_or_else(samples::default_dir))? {
        println!("作成しました: {}", path.display());
    }
    if let Some(png) = png {
        write_png(&png)?;
    }
    Ok(())
}

fn write_png(dir: &Path) -> samples::Result<()> {
    std::fs::create_dir_all(dir)?;
    for sample in samples::SAMPLES {
        let project = (sample.build)()?;
        for (index, sheet) in project.sheets.iter().enumerate() {
            let defs = madake_core::sheet_symbol_defs(sheet);
            let svg = madake_core::svg::project_sheet_to_svg(&project, sheet.id, &defs).ok_or("no sheet")?;
            let image = madake_core::raster::svg_to_png(&svg, 6.0, None)?;
            std::fs::write(dir.join(format!("{}-{}.png", sample.name, index + 1)), image.png)?;
        }
    }
    Ok(())
}
