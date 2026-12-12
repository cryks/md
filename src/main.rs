//! CLI 引数を解釈し、最初の Markdown 読み込みを pager へ渡す。
//! 端末状態と再読み込みのライフサイクルは `pager` が所有し、この層では扱わない。

mod code;
mod color_mode;
mod diff;
mod inline;
mod mermaid;
mod pager;
mod renderer;
mod style;
mod table;

use std::{fs, path::PathBuf, process};

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};

use crate::style::Scheme;

#[derive(Debug, Parser)]
#[command(name = "md", version, about = "View Markdown files in your terminal")]
struct Args {
    #[arg(short, long, help = "Reload the file when it changes")]
    watch: bool,
    #[arg(
        long,
        value_enum,
        value_name = "SCHEME",
        help = "Color scheme [default: follows the terminal background]"
    )]
    scheme: Option<SchemeName>,
    file: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum SchemeName {
    Dark,
    Light,
}

impl SchemeName {
    fn scheme(self) -> &'static Scheme {
        match self {
            Self::Dark => &Scheme::DARK,
            Self::Light => &Scheme::LIGHT,
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("md: {error:#}");
        process::exit(1);
    }
}

fn run() -> Result<()> {
    let args = Args::parse();
    let source = fs::read_to_string(&args.file)
        .with_context(|| format!("failed to read {}", args.file.display()))?;

    pager::run(
        args.file,
        source,
        args.watch,
        args.scheme.map(SchemeName::scheme),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_watch_option() {
        let args = Args::try_parse_from(["md", "--watch", "notes.md"]).unwrap();

        assert!(args.watch);
        assert_eq!(args.file, PathBuf::from("notes.md"));

        let args = Args::try_parse_from(["md", "-w", "notes.md"]).unwrap();
        assert!(args.watch);
    }

    #[test]
    fn parses_scheme_option() {
        let args = Args::try_parse_from(["md", "--scheme", "light", "notes.md"]).unwrap();
        assert_eq!(args.scheme, Some(SchemeName::Light));

        let args = Args::try_parse_from(["md", "--scheme", "dark", "notes.md"]).unwrap();
        assert_eq!(args.scheme, Some(SchemeName::Dark));
    }

    #[test]
    fn scheme_is_left_to_the_terminal_by_default() {
        let args = Args::try_parse_from(["md", "notes.md"]).unwrap();

        assert_eq!(args.scheme, None);
    }

    #[test]
    fn watch_is_disabled_by_default() {
        let args = Args::try_parse_from(["md", "notes.md"]).unwrap();

        assert!(!args.watch);
    }
}
