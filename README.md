## Build

```bash
cargo check --workspace
cargo build --features ebpf
```

Without the `ebpf` feature (`--no-default-features` on `proxyjail-cli`), the
CLI starts the TCP runtime without an eBPF event producer. This is useful for
compiling and testing the runtime pieces, but intercepted connections cannot be
correlated or proxied.

## Features

### Implemented

- [x] eBPF `cgroup/connect4` redirect and original-destination storage
- [x] eBPF `sockops` event emission over ring buffer
- [x] eBPF `cgroup/getpeername4` original destination
- [x] eBPF event / accepted TCP connection correlation with expiry
- [x] Blocking bidirectional TCP relay
- [x] Direct upstream connection when no proxy is configured
- [x] HTTP `CONNECT` proxy support with optional Basic authentication
- [x] CLI parsing for `run`, `attach`, and `daemon`
- [x] `attach --cgroup <path>` starts the eBPF producer and std runtime

### Planned / TODO

- [ ] Proxy chaining (`ProxyChain` currently uses only the first proxy)
- [ ] CLI `run` process launch and supervision
- [ ] `attach` targets: `--pid`, `--container`, `--netns`
- [ ] `daemon` mode and watch-label container capture
- [ ] CLI config file loading and debug logging
- [ ] Wire CLI `--proxy` arguments into the runtime config
- [ ] Graceful cancellation of the eBPF polling loop and worker threads
- [ ] Queue / pending-item limits and explicit overload behavior
- [ ] Other probe attachment targets (process, interface, namespace, ...)
- [ ] SOCKS5 / UDP proxy support
- [ ] Tokio/mio runtime backend (future; not the current plan)

## Current behavior

- eBPF events and accepted TCP sockets may arrive in either order.
- The coordinator stores unmatched items and expires them after
  `pending_timeout`.
- A matched connection opens `original_destination` and relays bytes in both
  directions.
- The blocking relay uses two OS threads per active proxied connection.
- The internal standard-library `mpsc::channel` is unbounded. Before production,
  add queue limits, pending-item limits, and explicit overload behavior.
- The CLI currently does not implement child-process supervision or graceful
  cancellation of the eBPF polling loop; those are application-lifecycle tasks
  for a later iteration.

The listener binds to `127.0.0.1` with an OS-assigned ephemeral port. The
printed "Proxy listener ready on ..." line reports the actual bound port, and
the eBPF redirect target is configured to match it.
