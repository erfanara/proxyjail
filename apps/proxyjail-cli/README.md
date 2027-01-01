# proxyjail-cli

Command-line front end for ProxyJail. For architecture details, see
[`docs/architecture.md`](../../docs/architecture.md).

## Build

```bash
cargo build -p proxyjail-cli --release
```

The default `ebpf` feature requires Linux and the eBPF/libbpf build
dependencies. Build without eBPF to test the runtime alone:

```bash
cargo build -p proxyjail-cli --no-default-features
```

## Usage

```bash
# Intercept outgoing TCP connections from a cgroup
sudo target/release/proxyjail-cli attach --cgroup /sys/fs/cgroup/<path>
```

The listener binds to `127.0.0.1` on an ephemeral port and prints the bound
address.

### Subcommands

| Subcommand | Status | Notes |
| --- | --- | --- |
| `attach` | Partially implemented | Only `--cgroup` works; `--pid`, `--container`, and `--netns` are stubs |
| `run` | Placeholder | Accepts `--proxy` and a command; does not launch it yet |
| `daemon` | Placeholder | No-op for now |

Passing a bare command without a subcommand is treated as `run`.

### Flags

- `-x, --proxy <ADDR>` (on `attach` and `run`): repeatable, but currently not
  wired into the runtime configuration. The runtime defaults to an HTTP proxy
  at `127.0.0.1:2080`.
- `-c, --config <FILE>`: accepted but not loaded yet.
- `-d, --debug`: accepted but not wired to logging yet.

See [`docs/roadmap.md`](../../docs/roadmap.md) for planned CLI work.
