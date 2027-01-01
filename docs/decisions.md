# Decisions

Short notes on design choices. New entries can use the same headings.

## 0001 — Standard-library runtime, no async runtime

**Decision:** Use OS threads and `std::sync::mpsc` channels for the runtime;
do not depend on `tokio` or `mio`.

**Reason:** The workload is small and thread-per-role is sufficient. Pulling in
an async runtime is overkill for a listener, an event forwarder, and a
coordinator.

**Status:** Active. `proxyjail-runtime` keeps a `std_runtime` module so an
alternative backend could be added later if needed.

## 0002 — eBPF event contract includes the client tuple

**Decision:** `EbpfEvent` carries `pid_tgid`, the full `client` socket address,
and `original_destination`. The BPF program must populate the exact client
endpoint (IP + port) before publishing the ring-buffer record.

**Reason:** Correlation with accepted sockets keys on the address returned by
`TcpStream::peer_addr()`. The earlier 16-byte event containing only PID and
original destination is not enough for the matching strategy implemented in
`proxyjail-core::Correlator`.

**Constraints:**

- `client` must exactly match `TcpStream::peer_addr()` on the accepted local
  connection.
- The source port is not available in the initial cgroup `connect4` hook; the
  BPF program collects it later (e.g. in `sockops`) before publishing.
- Do not assume the source port seen at redirect time survives NAT or other
  redirection without verifying the endpoint the listener observes.
- The 24-byte ring-buffer layout lives in
  `crates/proxyjail-ebpf/bpf/event.h` and must stay in sync with the Rust
  parser in `proxyjail-ebpf`.

## 0003 — Correlate events and accepted sockets in either order

**Decision:** The correlator keeps pending items from both sides with an
expiry timeout, matches when the counterpart arrives, and drops duplicates
with the same key.

**Reason:** The ring-buffer event and the accepted TCP connection race; either
may arrive first. Expiry prevents unbounded growth from unmatched events.
