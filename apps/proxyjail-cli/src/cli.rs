use std::{ffi::OsString, path::PathBuf};
use clap::{Parser, Subcommand};

use crate::subcommands::{attach::AttachArgs, run::RunArgs};

#[derive(Parser, Debug)]
#[command(name = "proxyjail", version, about, long_about=None, arg_required_else_help = true)]
pub struct Cli {
    /// Sets a custom config file
    // TODO(plan): Load configuration from the supplied file.
    #[arg(short, long, value_name = "FILE")]
   pub config: Option<PathBuf>,

    /// Turn debugging information on
    // TODO(plan): Use the debug level to configure logging output.
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub debug: u8,

    #[command(subcommand)]
    pub command: Option<Commands>,
}


#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Attach to an existing process or namespace
    Attach(AttachArgs),

    /// Run a command (also the default when no subcommand is given)
    Run(RunArgs),

    /// Start the daemon
    Daemon,
}

pub fn get_cli() -> Cli {
    let mut argv: Vec<OsString> = std::env::args_os().collect();

    // Keep help/version and explicit subcommands at the top level.
    let first = argv.get(1).and_then(|s| s.to_str());
    let explicit = matches!(
        first,
        Some("attach" | "run" | "daemon" | "help" | "--help" | "-h" | "--version")
    );

    // Otherwise, treat the arguments as `run` arguments.
    if argv.len() > 1 && !explicit {
        argv.insert(1, OsString::from("run"));
    }

    Cli::parse_from(argv)
}
