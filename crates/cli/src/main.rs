use std::{
    io::{IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{Parser, Subcommand, ValueEnum};
use nyayapatra_converter_core::{Direction, ProcessedRules, convert_docx};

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
        #[arg(allow_hyphen_values = true)]
        input: Option<String>,
    },
    /// Convert docx input
    Docx {
        /// Convert input docx to the target
        #[arg(long, short)]
        to: Target,

        input: PathBuf,

        #[arg(long, short)]
        output: PathBuf,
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
        Some(input) => input,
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
fn convert_document(direction: Direction, input: PathBuf, output: PathBuf) -> Result<(), String> {
    let rules = ProcessedRules::builtin(direction);
    let same = match (input.canonicalize(), output.canonicalize()) {
        (Ok(input), Ok(output)) if input == output => true,
        _ => false,
    };
    if same || input == output {
        return Err("Input and Output file must be different.".into());
    }
    let bytes =
        std::fs::read(&input).map_err(|e| format!("Failed to read {}: {e}", input.display()))?;
    let converted = convert_docx(&bytes, direction, &rules)
        .map_err(|e| format!("Failed to convert {}: {e}", input.display()))?;
    std::fs::write(&output, converted)
        .map_err(|e| format!("Failed to write {}: {e} ", output.display()))?;
    Ok(())
}

fn main() -> ExitCode {
    let converter = match Nyayapatra::parse().converter {
        Converter::Text { to, input } => convert_text(to.into(), input),
        Converter::Docx { to, input, output } => convert_document(to.into(), input, output),
    };
    match converter {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nyayapatra: {e}");
            ExitCode::FAILURE
        }
    }
}
