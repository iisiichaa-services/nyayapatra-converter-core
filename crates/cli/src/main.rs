use clap::{Parser, Subcommand, ValueEnum};
use nyayapatra_converter_core::Direction;

/// Nyayapatra CLI
#[derive(Parser, Debug)]
#[command(
    version,
    about,
    long_about = "Nyayapatra CLI to convert Preeti <-> Unicode"
)]
struct Nyayapatra {
    #[command(subcommand)]
    command: Converter,
}

/// Text or docx converter sub command
#[derive(Subcommand, Debug)]
enum Converter {
    /// Convert text input
    Text {
        /// Convert input text to the target
        #[arg(long, short)]
        to: Target,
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

fn main() {
    let cli = Nyayapatra::parse();
    println!("Chalyo {cli:?}")
}
