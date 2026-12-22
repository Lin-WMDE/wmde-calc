// SPDX-License-Identifier: GPL-3.0-only

fn main() {
    let library = pkg_config::Config::new()
        .atleast_version("5.0")
        .probe("libqalculate")
        .expect("libqalculate and its pkg-config file are needed to build");

    cxx_build::bridge("src/engine/mod.rs")
        .file("src/engine/bridge.cc")
        .includes(library.include_paths)
        .std("c++17")
        .compile("wmde-calc-bridge");

    println!("cargo:rerun-if-changed=src/engine/bridge.cc");
    println!("cargo:rerun-if-changed=src/engine/bridge.h");
    // The strings are compiled into the binary, and cargo does not see them by itself.
    println!("cargo:rerun-if-changed=i18n");
}
