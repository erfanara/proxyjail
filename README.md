<div align="center">

# ProxyJail

[![CI](https://github.com/erfanara/proxyjail/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/erfanara/proxyjail/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

**Transparent, eBPF-powered proxyfier for Linux processes and containers.**

Redirect outgoing connections to a proxy on the fly — no app changes.

[How it works](#how-it-works) · [Build](#build) · [Usage](#usage) · [Status](#status) · [Docs](docs/structure.md)

<img src="docs/aizen.jpg" alt="proxyjail banner" width="100%">

<sub><i>“No matter what may happen… As long as you walk by my side… There shall be no enemy that can stand before us.”</i> — Sōsuke Aizen</sub>

</div>

---

## Why proxyjail

Most apps let you configure a proxy. The rest don't. `proxyjail` enforces it at the kernel level: outgoing TCP connections are intercepted via eBPF, their original destination is preserved, and traffic is relayed through a local proxy listener.

- **Zero-config interception** — works for any binary, including static ones
- **cgroup v2 scoping** — jail only the processes you choose
- **Original destination preserved** — `getpeername()` still reports the real target
- **Standard-library runtime** — no `tokio`, no async runtime, just OS threads

## How it works

```mermaid
flowchart LR
    A[App / Container] -->|connect to real host| B[eBPF cgroup/connect4]
    B -->|redirect| C[Local proxy listener]
    B -.->|ring buffer event| D[Correlator]
    D -->|match client tuple| C
    C -->|HTTP CONNECT| E[Upstream proxy]
    E --> F[Destination]
```

1. **`connect4`** redirects the socket to a local listener and saves the original destination per-socket.
2. **`sockops`** emits a ring-buffer event with the client tuple once the source port is known.
3. **The runtime** correlates events with accepted sockets (in either order, with expiry), then relays bytes bidirectionally through the configured proxy.

## Build

Requires Linux, a recent Rust toolchain, and the eBPF/libbpf build dependencies (`clang`, `gcc`, `libelf`, `zlib`, kernel BTF). On Debian/Ubuntu, install `libc6-dev`; the build script automatically adds the system multiarch include directory when needed.

```bash
cargo check --workspace
cargo build -p proxyjail-cli --release
```

Without eBPF (`cargo build -p proxyjail-cli --no-default-features`), the CLI starts the TCP runtime with no event producer — useful for testing the runtime only.

Prebuilt release binaries are statically linked against musl, so they do not depend on the host glibc version. Building a static musl release additionally requires `musl-tools`, `make`, `autoconf`, `automake`, `libtool`, `gettext`, `autopoint`, `flex`, `bison`, and `gawk` for the vendored libelf/libbpf sources.

## Usage

```bash
# Intercept every TCP connection from a cgroup
sudo target/release/proxyjail-cli attach --cgroup /sys/fs/cgroup/<path>
```

The listener binds to `127.0.0.1` on an ephemeral port and prints the bound address; the eBPF redirect target is configured to match it.

Subcommands: `attach`, `run`, `daemon`. But Currently Only `attach --cgroup` works.

## Status

Early-stage, active experiment. What works:

- Currently only cgroup attach mode via ebpf is supported.
- HTTP proxy

Planned:

- Other attach modes: pid, container, network namespace, ...
- Proxy chaining, SOCKS5, UDP, IPv6
- CLI `run` process launch/supervision, `daemon` mode
- `attach` targets: `--pid`, `--container`, `--netns`
- Config file loading, graceful cancellation, queue limits
- kubernetes operator

## Project layout

| Crate | Responsibility |
| --- | --- |
| `proxyjail-core` | Shared event types and correlation logic |
| `proxyjail-ebpf` | BPF program and libbpf loader |
| `proxyjail-runtime` | Listener, coordinator, proxy client, TCP relay |
| `proxyjail-cli` | `clap` CLI (`proxyjail-cli`) |

See [`docs/`](docs/) for architecture notes, decisions, and plans.

## License

ProxyJail is licensed under the GNU General Public License v3.0 or later. See [`LICENSE`](LICENSE) for the full text.
