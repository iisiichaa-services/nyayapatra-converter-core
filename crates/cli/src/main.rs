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
    ToUnicode {
        #[arg(allow_hyphen_values = true)]
        text: Option<String>,
    },
    /// Convert Unicode text to Preeti (reads stdin when TEXT is omitted)
    ToPreeti {
        #[arg(allow_hyphen_values = true)]
        text: Option<String>,
    },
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
                .map_err(|e| {
                    format!("cannot read stdin: {e} (input must be UTF-8; convert with e.g. `iconv -f cp1252 -t utf-8`)")
                })?;
            write!(out, "{}", direction.convert(&rules, &s))
        }
    };
    match res.and_then(|()| out.flush()) {
        // e.g. `| head`: the reader left, which is not an error.
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        r => r,
    }
    .map_err(|e| format!("cannot write output: {e}"))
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
    // Write beside OUT and rename over it, so a failed write never destroys an existing OUT.
    let mut tmp = output.clone().into_os_string();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, out)
        .and_then(|()| std::fs::rename(&tmp, &output))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
        .map_err(|e| format!("cannot write {}: {e}", output.display()))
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
