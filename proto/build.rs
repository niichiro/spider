//! Compiles `spider.v1` into the tonic client and server stubs.

use std::path::PathBuf;

const PROTOS: &[&str] = &[
    "spider/v1/auth.proto",
    "spider/v1/conversations.proto",
    "spider/v1/events.proto",
    "spider/v1/messages.proto",
    "spider/v1/users.proto",
];

fn main() {
    // Absolute paths: a build script must not depend on its working directory.
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    let protos: Vec<PathBuf> = PROTOS.iter().map(|proto| manifest.join(proto)).collect();
    tonic_prost_build::configure()
        .file_descriptor_set_path(out.join("spider.bin"))
        .compile_protos(&protos, &[manifest])
        .expect("spider.v1 compiles: it is this crate's own source");
}
