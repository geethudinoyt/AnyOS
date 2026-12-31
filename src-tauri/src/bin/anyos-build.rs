//! `anyos-build` — local Linux build worker for coding agents, powered by AnyOS.
//!
//! Run `anyos-build --help` for CLI usage or `anyos-build mcp` for the stdio
//! MCP server.

fn main() {
    std::process::exit(anyos_lib::builder::cli_main());
}
