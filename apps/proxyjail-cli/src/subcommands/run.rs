use clap::Parser;
use std::ffi::OsString;

#[derive(Parser, Debug)]
pub struct RunArgs {
    /// Proxy to use; repeat to form a chain
    #[arg(short = 'x', long = "proxy", action = clap::ArgAction::Append)]
    pub proxy: Vec<String>,

    /// Program and its arguments
    // TODO(plan): Launch and supervise the program with the runtime attached.
    #[arg(
        value_name = "COMMAND",
        required = true,
        num_args = 1..,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    pub command: Vec<OsString>,
}
