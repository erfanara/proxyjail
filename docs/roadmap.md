# Roadmap

Single place for current status and planned work.

## Working now

- `proxyjail attach --cgroup <path>` with the eBPF cgroup redirect program
- Local listener on `127.0.0.1` with an ephemeral port
- HTTP `CONNECT` upstream proxy and bidirectional TCP relay
- Correlation of ring-buffer events and accepted sockets
- `clap` CLI and CI/release-plz pipeline (single `proxyjail` release binary)
- Builds without eBPF via `--no-default-features`

## Planned

### Attach targets

- [ ] `--pid` attachment
- [ ] `--container` attachment (Docker/Podman resolver)
- [ ] `--netns` attachment
- [ ] Other probe attachment kinds (process, interface, namespace, ...)

Future CLI shape:

```text
target:  --pid 1234 | --cgroup <path> | --netns <path> | --container <name>
             │
             └─ container resolver (Docker/Podman API) → { pid, cgroup, netns }
                                                               │
backend:  LD_PRELOAD | eBPF cgroup/connect | nftables (TPROXY/REDIRECT) | TUN
```

### Proxy and runtime

- [ ] Wire CLI proxy arguments into the runtime config
- [ ] Proxy chaining (currently only the first proxy in the chain is used)
- [ ] SOCKS5
- [ ] UDP support
- [ ] IPv6
- [ ] Optional `tokio`/`mio` backend (kept as a future experiment alongside `std_runtime`)

### CLI and operations

- [ ] Implement `run` (launch/supervise a command with the runtime attached)
- [ ] Implement `daemon` mode and watch-label container capture
- [ ] Config file loading (`--config`)
- [ ] Logging tied to `--debug`
- [ ] CLI standards (flags, logging, graceful cancellation, queue limits)
- [ ] Packaging

### Kubernetes

- [ ] `proxyjail-operator` crate (not yet in the workspace)

## Example future usage

```bash
proxyjail attach --container my-app --chain work
proxyjail attach --netns /run/netns/vpn1 --chain tor
proxyjail run --chain work -- curl https://example.com
proxyjail daemon --watch-label yourtool.profile
```
