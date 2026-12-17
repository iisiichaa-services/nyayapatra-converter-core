use std::{
    fs::{self, File},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand, ValueEnum};
use nyayapatra_converter_core::{Direction, ProcessedRules, convert_docx};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

mod mcp;
/// Nyayapatra CLI
#[derive(Parser, Debug)]
#[command(
    version,
    about,
    long_about = "Nyayapatra CLI to convert Preeti <-> Unicode"
)]
struct NyayapatraCLI {
    #[command(subcommand)]
    sub_command: SubCommand,
}

/// Text or docx converter sub command
#[derive(Subcommand, Debug)]
enum SubCommand {
    /// Start MCP
    Mcp,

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

#[derive(Debug, ValueEnum, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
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

fn convert_file(
    direction: Direction,
    rules: &ProcessedRules,
    input: &Path,
) -> Result<Vec<u8>, String> {
    let bytes = fs::read(input).map_err(|e| format!("Failed to read {}: {e}", input.display()))?;
    convert_docx(&bytes, direction, rules)
        .map_err(|e| format!("Failed to convert {}: {e}", input.display()))
}

fn convert_document(direction: Direction, input: PathBuf, output: PathBuf) -> Result<(), String> {
    let is_same = matches!((input.canonicalize(), output.canonicalize()), (Ok(input),Ok(output)) if input == output);
    if is_same || input == output {
        return Err("Input and Output file must be different.".into());
    }
    let converted_bytes = convert_file(direction, &ProcessedRules::builtin(direction), &input)?;
    let output = output.canonicalize().unwrap_or(output);

    write_output(&output, &converted_bytes)
        .map_err(|e| format!("cannot write {}: {e}", output.display()))
}

fn write_output(output: &Path, bytes: &[u8]) -> io::Result<()> {
    let perms = match File::options().write(true).open(output) {
        Ok(mut file) => {
            let meta = file.metadata()?;
            // Devices and pipes: write in place, a rename would replace them.
            if !meta.is_file() {
                return file.write_all(bytes);
            }
            Some(meta.permissions())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let mut temp = output.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let mut file = File::create_new(&temp)?;
    let written = perms
        .map_or(Ok(()), |p| file.set_permissions(p))
        .and_then(|()| file.write_all(bytes))
        .and_then(|()| fs::rename(&temp, output));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

fn main() -> ExitCode {
    let result = match NyayapatraCLI::parse().sub_command {
        SubCommand::Text { to, input } => convert_text(to.into(), input),
        SubCommand::Docx { to, input, output } => convert_document(to.into(), input, output),
        SubCommand::Mcp => mcp::run().map_err(|e| e.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nyayapatra: {e}");
            ExitCode::FAILURE
        }
    }
}
