#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use nyayapatra_converter_core::{Direction, ProcessedRules, convert_docx};

#[derive(Parser)]
#[command(version, about = "Convert Nepali text between Preeti and Unicode")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert Preeti text to Unicode (reads stdin when TEXT is omitted)
    ToUnicode { text: Option<String> },
    /// Convert Unicode text to Preeti (reads stdin when TEXT is omitted)
    ToPreeti { text: Option<String> },
    /// Convert a .docx file (preview quality)
    Docx {
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        to: Target,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Target {
    Unicode,
    Preeti,
}

impl Target {
    fn direction(self) -> Direction {
        match self {
            Target::Unicode => Direction::PreetiToUnicode,
            Target::Preeti => Direction::UnicodeToPreeti,
        }
    }
}

fn text(direction: Direction, arg: Option<String>) -> Result<(), String> {
    let rules = ProcessedRules::builtin(direction);
    let mut out = std::io::stdout().lock();
    let res = match arg {
        Some(t) => writeln!(out, "{}", direction.convert(&rules, &t)),
        None => {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .map_err(|e| format!("cannot read stdin: {e}"))?;
            write!(out, "{}", direction.convert(&rules, &s))
        }
    };
    res.map_err(|e| format!("cannot write output: {e}"))
}

fn docx(input: PathBuf, output: PathBuf, direction: Direction) -> Result<(), String> {
    // Also catches `./a.docx` vs `a.docx` and symlinks; a missing output simply isn't canonical.
    let same = matches!((input.canonicalize(), output.canonicalize()), (Ok(i), Ok(o)) if i == o);
    if same || input == output {
        return Err("refusing to overwrite the input file; choose a different -o path".into());
    }
    let bytes =
        std::fs::read(&input).map_err(|e| format!("cannot read {}: {e}", input.display()))?;
    let rules = ProcessedRules::builtin(direction);
    let out = convert_docx(&bytes, direction, &rules)
        .map_err(|e| format!("cannot convert {}: {e}", input.display()))?;
    std::fs::write(&output, out).map_err(|e| format!("cannot write {}: {e}", output.display()))
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::ToUnicode { text: t } => text(Direction::PreetiToUnicode, t),
        Command::ToPreeti { text: t } => text(Direction::UnicodeToPreeti, t),
        Command::Docx { input, output, to } => docx(input, output, to.direction()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nyayapatra: {e}");
            ExitCode::FAILURE
        }
    }
}
