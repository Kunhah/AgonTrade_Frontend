use std::env;
use std::io;
use std::path::{Path, PathBuf};

fn find_proto_root(manifest_dir: &Path) -> Result<PathBuf, io::Error> {
    let candidates = [
        manifest_dir.join("../../proto"),
        manifest_dir.join("../proto"),
        manifest_dir.join("proto"),
    ];

    for candidate in candidates {
        let frontend_proto = candidate.join("epochalquant_frontend.proto");
        let bot_proto = candidate.join("epochalquant_bot.proto");
        if frontend_proto.exists() && bot_proto.exists() {
            return Ok(candidate);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "Could not find proto root containing epochalquant_frontend.proto and epochalquant_bot.proto from {}",
            manifest_dir.display()
        ),
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let proto_root = find_proto_root(&manifest_dir)?;
    let bot_proto = proto_root.join("epochalquant_bot.proto");
    let frontend_proto = proto_root.join("epochalquant_frontend.proto");

    println!("cargo:rerun-if-changed={}", bot_proto.display());
    println!("cargo:rerun-if-changed={}", frontend_proto.display());
    println!("cargo:rerun-if-changed={}", proto_root.display());

    tonic_prost_build::configure()
        .build_server(false)
        .build_client(true)
        .build_transport(false)
        .compile_protos(&[bot_proto, frontend_proto], &[proto_root])?;

    Ok(())
}
