//! `madake` コマンド本体。

use std::process::ExitCode;

use clap::FromArgMatches;
use madake_cli::{help, run, Cli, HttpClient};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    // ヘルプの言語は解析の前に決める。引数そのものは元の値 (OsString) を解析する
    let matches = help::command(help::requested_lang(&args)).get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    let client = match HttpClient::new(cli.port) {
        Ok(c) => c.lang(cli.request_lang()),
        Err(e) => {
            eprintln!("madake: {}", e.message(cli.lang));
            return ExitCode::FAILURE;
        }
    };
    match run(&cli, &client) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        // 検算が合わなかったときは、結果を標準出力へ出して失敗で終わる (スクリプトが読める)
        Err(madake_cli::CliError::CheckFailed(report)) => {
            println!("{report}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("madake: {}", e.message(cli.lang));
            ExitCode::FAILURE
        }
    }
}
