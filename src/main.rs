use clap::{Parser, Subcommand};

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
    Import,
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Import => {
            println!("Import command called (not implemented yet)");
        }
    }
}
