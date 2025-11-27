use clap::{Parser, Subcommand};
use std::path::PathBuf;

mod metadata;
mod subcommands;

#[derive(Parser)]
#[command(name = "desqueeze")]
#[command(about = "A CLI for managing and processing photos", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Import photos from a camera or directory
    Import {
        /// Input directory (e.g., SD card mount point)
        #[arg(short, long)]
        input_dir: PathBuf,

        /// Output directory where photos will be stored
        #[arg(short, long)]
        output_dir: PathBuf,

        /// Name for this import (will be combined with today's date)
        #[arg(short = 'n', long)]
        import_name: String,

        /// Desqueeze anamorphic photos by stretching horizontally (default ratio: 1.33)
        #[arg(long, num_args = 0..=1, default_missing_value = "1.33")]
        desqueeze: Option<f64>,
    },
    /// Clear the import cache (allows re-importing previously imported photos)
    ClearCache,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Import {
            input_dir,
            output_dir,
            import_name,
            desqueeze,
        } => {
            subcommands::import::run(input_dir, output_dir, import_name, desqueeze)?;
        }
        Commands::ClearCache => {
            subcommands::clear_cache::run()?;
        }
    }

    Ok(())
}
