use clap::Args;

use std::{io, net::SocketAddr, sync::mpsc, time::Duration};

use proxyjail_core::EbpfEvent;
use proxyjail_runtime::std_runtime::{self, StdRuntimeConfig};

use std::{path::PathBuf, thread};

#[derive(Args, Debug)]
pub struct AttachArgs {
    #[arg(short = 'x', long = "proxy", action = clap::ArgAction::Append)]
    pub proxy: Vec<String>,

    #[command(flatten)]
    pub target: AttachTarget,
}

#[derive(Args, Debug)]
#[group(required = true, multiple = false)]
pub struct AttachTarget {
    #[arg(short = 'p', long)]
    pid: Option<u32>,

    #[arg(short = 'c', long)]
    container: Option<String>,

    #[arg(short = 'n', long)]
    netns: Option<String>,

    #[arg(short = 'g', long)]
    cgroup: Option<String>,
}

fn attach_to_pid(pid: u32, proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}
fn attach_to_container(container: String, proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}
fn attach_to_netns(netns: String, proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}

fn attach_to_cgroup(cgroup: String, proxy: Vec<String>) -> io::Result<()> {
    let (event_tx, event_rx) = mpsc::channel::<EbpfEvent>();

    let cgroup_path = PathBuf::from(cgroup);
    let ebpf_config = proxyjail_ebpf::EbpfConfig {
        cgroup_path,
        ..proxyjail_ebpf::EbpfConfig::default()
    };

    thread::Builder::new()
        .name("proxyjail-ebpf-poller".into())
        .spawn(move || {
            if let Err(err) = proxyjail_ebpf::run(ebpf_config, event_tx) {
                eprintln!("eBPF poller failed: {err:#}");
            }
        })?;
    let config = StdRuntimeConfig {
        listen_addr: SocketAddr::from(([127, 0, 0, 1], 10000)),
        connect_timeout: Duration::from_secs(5),
        pending_timeout: Duration::from_secs(10),
        cleanup_interval: Duration::from_millis(250),
    };

    std_runtime::run(config, event_rx)
}

pub fn attach(args: AttachArgs) -> io::Result<()> {
    let AttachArgs { proxy, target } = args;

    match (target.pid, target.container, target.netns, target.cgroup) {
        (Some(pid), None, None, None) => attach_to_pid(pid, proxy),
        (None, Some(container), None, None) => attach_to_container(container, proxy),
        (None, None, Some(netns), None) => attach_to_netns(netns, proxy),
        (None, None, None, Some(cgroup)) => attach_to_cgroup(cgroup, proxy),
        _ => unreachable!("clap validates that exactly one target is set"),
    }
}
