use clap::Args;

use std::{io, net::SocketAddr, sync::mpsc, time::Duration};

use proxyjail_core::EbpfEvent;
use proxyjail_runtime::std_runtime::{self, StdRuntimeConfig};
use proxyjail_runtime::std_runtime::proxy::{Socks5Proxy, ProxyOptions};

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

fn attach_to_pid(_pid: u32, _proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}
fn attach_to_container(_container: String, _proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}
fn attach_to_netns(_netns: String, _proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}

fn attach_to_cgroup(_cgroup: String, _proxy: Vec<String>) -> io::Result<()> {
    let (event_tx, event_rx) = mpsc::channel::<EbpfEvent>();

    let cgroup_path = PathBuf::from(_cgroup);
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
        proxies: vec![Socks5Proxy::new(SocketAddr::from(([127, 0, 0, 1], 2080)))],
        proxy_options: ProxyOptions::default(),
    };

    std_runtime::run(config, event_rx)
}

pub fn attach(args: AttachArgs) -> io::Result<()> {
    let AttachArgs { proxy, target } = args;

    match (target.pid, target.container, target.netns, target.cgroup) {
        (Some(_pid), None, None, None) => attach_to_pid(_pid, proxy),
        (None, Some(_container), None, None) => attach_to_container(_container, proxy),
        (None, None, Some(_netns), None) => attach_to_netns(_netns, proxy),
        (None, None, None, Some(_cgroup)) => attach_to_cgroup(_cgroup, proxy),
        _ => unreachable!("clap validates that exactly one target is set"),
    }
}
