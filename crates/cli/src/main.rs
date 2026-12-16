use std::{
    io::{self, IsTerminal, Write},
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

        /// text to convert
        #[arg(allow_hyphen_values = true)]
        input: Option<String>,
    },
    /// Convert docx input
    Docx {
        /// Convert input docx to the target
        #[arg(long, short)]
        to: Target,

        /// docx file to convert
        input: PathBuf,

        /// output file name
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
            std::io::read_to_string(std::io::stdin())
                .map_err(|e| format!("Cannot read stdin: {e}"))?
        }
    };
    let mut out = std::io::stdout().lock();
    let converted = direction.convert(&rules, &result);
    let response = if converted.ends_with("\n") {
        write!(out, "{}", converted)
    } else {
        writeln!(out, "{}", converted)
    }
    .and_then(|()| out.flush());

    match response {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(format!("Failed: {error}")),
    }
}

fn convert_document(direction: Direction, input: PathBuf, output: PathBuf) -> Result<(), String> {
    let rules = ProcessedRules::builtin(direction);
    let is_same = matches!((input.canonicalize(), output.canonicalize()), (Ok(input),Ok(output)) if input == output);
    if is_same || input == output {
        return Err("Input and Output file must be different.".into());
    }
    let bytes =
        std::fs::read(&input).map_err(|e| format!("Failed to read {}: {e}", input.display()))?;
    let converted_bytes = convert_docx(&bytes, direction, &rules)
        .map_err(|e| format!("Failed to convert {}: {e}", input.display()))?;
    let output = output.canonicalize().unwrap_or(output);

    // this way .tmp is always appended
    let mut temp_file = output.clone().into_os_string();
    temp_file.push(format!(".{}.tmp", std::process::id()));
    let temp_file = PathBuf::from(temp_file);
    let perms = std::fs::metadata(&output).map(|m| m.permissions());
    std::fs::write(&temp_file, converted_bytes)
        .and_then(|()| std::fs::rename(&temp_file, &output))
        .inspect(|()| {
            if let Ok(p) = perms {
                let _ = std::fs::set_permissions(&output, p);
            }
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temp_file);
        })
        .map_err(|e| format!("cannot write {}: {e}", output.display()))?;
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
