use std::io;

mod cli;
mod subcommands;

use crate::{
    cli::{Commands, get_cli},
    subcommands::attach::attach,
};

fn main() -> io::Result<()> {
    let cli = get_cli();

    match cli
        .command
        .expect("run is selected when no subcommand is given")
    {
        Commands::Run(args) => {
            println!("Proxies: {:?}", args.proxy);
            println!("Program: {:?}", args.command);
            // Launch `args.command[0]` with remaining args here.
            Ok(())
        }
        Commands::Attach(args) => attach(args),
        Commands::Daemon => {
            // TODO(plan): Start the daemon / watch-label capture here.
            Ok(())
        }
    }
}
