use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

use libbpf_cargo::SkeletonBuilder;

fn multiarch_include_dir() -> Option<PathBuf> {
    let output = Command::new("gcc").arg("-print-multiarch").output().ok()?;
    if !output.status.success() {
        return None;
    }

    let triplet = String::from_utf8(output.stdout).ok()?;
    let triplet = triplet.trim();
    if triplet.is_empty() {
        return None;
    }

    let path = Path::new("/usr/include").join(triplet);
    path.join("bits/libc-header-start.h")
        .is_file()
        .then_some(path)
}

fn main() {
    println!("cargo:rerun-if-changed=bpf/redirect_cgroup.bpf.c");
    println!("cargo:rerun-if-changed=bpf/bpf_sockopt_helpers.h");
    println!("cargo:rerun-if-changed=bpf/event.h");

    if env::var_os("CARGO_FEATURE_LIBBPF").is_none() {
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR must be set"));

    let out = out_dir.join("redirect_cgroup.skel.rs");

    let mut builder = SkeletonBuilder::new();
    builder.source("bpf/redirect_cgroup.bpf.c");

    // Debian/Ubuntu keep architecture-specific system headers in a multiarch
    // directory that clang does not search by default when targeting BPF.
    if let Some(include_dir) = multiarch_include_dir() {
        let mut include_arg = OsString::from("-I");
        include_arg.push(include_dir);
        builder.clang_args([include_arg]);
    }

    builder
        .build_and_generate(&out)
        .expect("failed to build BPF program and generate skeleton");
}
