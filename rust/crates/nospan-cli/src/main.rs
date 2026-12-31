//! `nospan`: the companion CLI. It instruments itself with nospan, so it is
//! inert unless an OTLP destination is configured.

use std::process::ExitCode;

use nospan_cli::{args::Cli, run};

fn main() -> ExitCode {
    let tel = nospan::init(nospan::Config::new("nospan", env!("CARGO_PKG_VERSION")));
    match tel.parse::<Cli>() {
        Ok(cli) => {
            let code = run::run(&cli.command, &tel, &|key| std::env::var(key).ok());
            tel.finish(code)
        }
        Err(code) => code,
    }
}
