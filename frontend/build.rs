use std::env;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let proto_root = manifest_dir.join("../../proto");
    let bot_proto = proto_root.join("epochalquant_bot.proto");
    let frontend_proto = proto_root.join("epochalquant_frontend.proto");

    tonic_build::configure()
        .build_server(false)
        .build_client(true)
        .build_transport(false)
        .compile_protos(&[bot_proto, frontend_proto], &[proto_root])?;

    Ok(())
}
