# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1](https://github.com/erfanara/proxyjail/compare/v0.1.0...v0.1.1) - 2027-01-01

### Other

- *(docs)* reorganize documentation

## [0.1.0](https://github.com/erfanara/proxyjail/releases/tag/v0.1.0) - 2027-01-01

### Fixed

- *(ebpf)* avoid libc headers in BPF program
- *(ebpf)* add multiarch include for BPF builds

### Other

- *(license)* add GPL-3.0 license
- *(workspace)* format code and fix clippy warnings
- *(runtime)* use ephemeral port instead of hardcoded 10000
- *(runtime)* simplify correlator,coordinator and configs
- *(proxy)* remove fast-socks5, tokio to keep project simple
- *(runtime)* use fast-socks5 as socks client provider
- *(cli)* now attach to cgroup works
- *(cli)* wip add run, attach, daemon subcommands
- *(cli)* first usage of clap cli library
- *(cli)* cargo enable ebpf feature by default
- *(proxyjail)* first commit
- *(correlator)* unit tests covering core functions
- *(ci)* simplify workflows and drop musl builds
- *(build)* pin Rust toolchain and configure static musl builds
- *(ebpf)* make proxyjail-core optional
