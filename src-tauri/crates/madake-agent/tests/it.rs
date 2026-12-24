//! One test binary for every integration test file that leaves the process environment alone.
//! Linking one binary instead of one per file is what keeps the check fast; a file that sets
//! environment variables stays its own binary (see `[[test]]` in Cargo.toml), because variables
//! are shared by the whole process.

mod anthropic_api;
mod backend;
mod conversation;
mod copilot_cli;
mod copilot_events;
mod gemini;
mod knowledge;
mod manager;
mod manager_copilot_provider;
mod manager_openai_provider;
mod openai_compat;
mod parser;
mod secrets;
mod tool_bridge;
