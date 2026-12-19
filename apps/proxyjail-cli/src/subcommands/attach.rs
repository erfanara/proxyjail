use clap::Args;

use std::{io, sync::mpsc};

use proxyjail_core::EbpfEvent;
use proxyjail_runtime::std_runtime::{self, StdRuntimeConfig};

#[derive(Args, Debug)]
pub struct AttachArgs {
    // TODO(plan): Wire CLI proxy arguments into the runtime config.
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

// TODO(plan): Implement PID-based attachment.
fn attach_to_pid(_pid: u32, _proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}
// TODO(plan): Implement container-based attachment (Docker/Podman resolver).
fn attach_to_container(_container: String, _proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}
// TODO(plan): Implement network-namespace-based attachment.
fn attach_to_netns(_netns: String, _proxy: Vec<String>) -> io::Result<()> {
    Ok(())
}

fn attach_to_cgroup(_cgroup: String, _proxy: Vec<String>) -> io::Result<()> {
    let config = StdRuntimeConfig::default();
    let listener = std_runtime::bind_listener(&config)?;

    #[cfg(feature = "ebpf")]
    let proxy_addr = listener.local_addr()?;

    let (event_tx, event_rx) = mpsc::channel::<EbpfEvent>();

    #[cfg(feature = "ebpf")]
    {
        let cgroup_path = std::path::PathBuf::from(_cgroup);
        let ebpf_config = proxyjail_ebpf::EbpfConfig {
            cgroup_path,
            proxy_addr,
            ..proxyjail_ebpf::EbpfConfig::default()
        };

        std::thread::Builder::new()
            .name("proxyjail-ebpf-poller".into())
            .spawn(move || {
                if let Err(err) = proxyjail_ebpf::run(ebpf_config, event_tx) {
                    eprintln!("eBPF poller failed: {err:#}");
                }
            })?;
    }

    // Without the `ebpf` feature, keep the channel alive but produce no events.
    #[cfg(not(feature = "ebpf"))]
    let _event_tx = event_tx;

    std_runtime::run_with_listener(config, listener, event_rx)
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
