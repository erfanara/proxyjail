use clap::Parser;

#[derive(Parser, Debug)]
pub struct AttachArgs {
    /// Proxy to use; repeat to form a chain
    #[arg(short = 'x', long = "proxy", action = clap::ArgAction::Append)]
    proxy: Vec<String>,

    /// Program PID to attach to
    #[arg(short = 'p', long)]
    pid: Option<u32>,

    /// Container name to attach to
    #[arg(short = 'c', long)]
    container: Option<String>,

    /// Network namespace to attach to
    #[arg(short = 'n', long)]
    netns: Option<String>,

    /// Cgroup path to attach to
    #[arg(short = 'g', long)]
    cgroup: Option<String>,
}
