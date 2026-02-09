fn main() {
    prost_build::compile_protos(&["src/update_metadata.proto"], &[""])
        .expect("cannot compile protos");

    built::write_built_file().expect("Failed to acquire build-time information");
}
