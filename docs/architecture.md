# Architecture

ProxyJail redirects outgoing TCP connections from a cgroup to a local listener
using eBPF, then relays those connections through an upstream HTTP proxy while
preserving the original destination.

## Crates

| Crate | Responsibility |
| --- | --- |
| `proxyjail-core` | Shared event types (`EbpfEvent`) and connection correlation logic |
| `proxyjail-ebpf` | BPF program and optional libbpf loader (`libbpf` feature) |
| `proxyjail-runtime` | Listener, coordinator, HTTP proxy client, and TCP relay |
| `proxyjail-cli` | `clap` CLI (`proxyjail-cli`) and subcommands |

```mermaid
graph TD
    proxyjail-cli --> proxyjail-core
    proxyjail-cli --> proxyjail-ebpf
    proxyjail-cli --> proxyjail-runtime

    proxyjail-ebpf --> proxyjail-core
    proxyjail-runtime --> proxyjail-core
```

> A Kubernetes operator (`proxyjail-operator`) is planned but not yet a
> workspace member. See [roadmap.md](roadmap.md).

## Connection flow

```mermaid
flowchart LR
    A[App / Container] -->|connect to real host| B[eBPF cgroup/connect4]
    B -->|redirect| C[Local proxy listener]
    B -.->|ring buffer event| D[Correlator]
    D -->|match client tuple| C
    C -->|HTTP CONNECT| E[Upstream proxy]
    E --> F[Destination]
```

1. **`connect4`** redirects the socket to the local listener and stores the
   original destination per socket.
2. **`sockops`** emits a ring-buffer event with the client tuple once the
   source port is known.
3. **The runtime** correlates events with accepted sockets (arriving in either
   order, with expiry), then relays bytes bidirectionally through the
   configured proxy.

Reference material for the BPF side:

- `crates/proxyjail-ebpf/bpf/redirect_cgroup.bpf.c` — BPF program
- `crates/proxyjail-ebpf/bpf/bpf_sockopt_helpers.h` — socket option helpers
- `crates/proxyjail-ebpf/bpf/event.h` — event ABI (see below)

### Event contract

`proxyjail-core` defines the userspace event:

```rust
pub struct EbpfEvent {
    pub pid_tgid: u64,
    pub client: SocketAddr,
    pub original_destination: SocketAddr,
}
```

The ring-buffer record defined in `crates/proxyjail-ebpf/bpf/event.h` is
24 bytes:

- `pid_tgid`: native-endian `u64` at offset 0
- `client_ip`: network-order IPv4 at offset 8
- `client_port`: network-order port at offset 12
- 2 bytes padding
- `original_ip`: network-order IPv4 at offset 16
- `original_port`: network-order port at offset 20
- 2 bytes tail padding

`client` must exactly match `TcpStream::peer_addr()` on the accepted local
connection; it is the correlation key. See
[decisions.md](decisions.md) for why the event carries the client tuple.

## Runtime (`proxyjail-runtime`)

The runtime lives in `std_runtime/` and uses the standard library only (no
async runtime):

- `listener` accepts local redirected connections
- `event_forwarder` moves `EbpfEvent`s from the eBPF producer into the runtime
- `coordinator` matches events and accepted sockets via `proxyjail-core::Correlator`
- `proxy` implements the HTTP `CONNECT` upstream client (`ProxyChain` is
  structured for chaining, but only the first proxy is used today)
- `relay` copies bytes bidirectionally once a connection is matched

## eBPF crate (`proxyjail-ebpf`)

The crate is only a loader shell by default. Enabling the `libbpf` feature
compiles the BPF program via `build.rs` and exposes `EbpfConfig` and `run`
for attaching the cgroup program.

## Visual assets

- [assets/arch.svg](assets/arch.svg) ([source](assets/arch.excalidraw))
- [assets/proxychains.svg](assets/proxychains.svg) ([source](assets/proxychains.excalidraw))
- [assets/Proxyjail.svg](assets/Proxyjail.svg)
- Talk decks live in [presentations/](presentations/).
