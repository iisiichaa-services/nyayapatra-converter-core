use std::{
    io::{IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{Parser, Subcommand, ValueEnum};
use nyayapatra_converter_core::{Direction, ProcessedRules};

/// Nyayapatra CLI
#[derive(Parser, Debug)]
#[command(
    version,
    about,
    long_about = "Nyayapatra CLI to convert Preeti <-> Unicode"
)]
struct Nyayapatra {
    #[command(subcommand)]
    converter: Converter,
}

/// Text or docx converter sub command
#[derive(Subcommand, Debug)]
enum Converter {
    /// Convert text input
    Text {
        /// Convert input text to the target
        #[arg(long, short)]
        to: Target,

        input: Option<String>,
    },
    /// Convert docx input
    Docx {
        /// Convert input docx to the target
        #[arg(long, short)]
        to: Target,
    },
}

#[derive(Debug, ValueEnum, Clone)]
enum Target {
    Preeti,
    Unicode,
}

impl From<Target> for Direction {
    fn from(target: Target) -> Self {
        match target {
            Target::Preeti => Direction::UnicodeToPreeti,
            Target::Unicode => Direction::PreetiToUnicode,
        }
    }
}

fn convert_text(direction: Direction, input: Option<String>) -> Result<(), String> {
    let rules = ProcessedRules::builtin(direction);
    let result = match input {
        Some(input) => direction.convert(&rules, &input),
        None if std::io::stdin().is_terminal() => return Err("Input is required".into()),
        None => {
            // support piped operation
            let piped = std::io::read_to_string(std::io::stdin())
                .map_err(|e| format!("Cannot read stdin {e}"))?;
            piped
        }
    };
    let mut out = std::io::stdout().lock();
    writeln!(out, "{}", direction.convert(&rules, &result))
        .and_then(|()| out.flush())
        .map_err(|error| format!("Failed: {error}"))?;
    Ok(())
}

/// Placeholder stub
fn convert_document(_direction: Direction, _path: PathBuf) -> Result<(), String> {
    Err("Not Implemented".into())
}

fn main() -> ExitCode {
    let converter = match Nyayapatra::parse().converter {
        Converter::Text { to, input } => convert_text(to.into(), input),
        Converter::Docx { to } => convert_document(to.into(), "".into()),
    };
    match converter {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nyayapatra: {e}");
            ExitCode::FAILURE
        }
    }
}
