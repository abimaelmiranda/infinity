fn main() {
    println!("cargo:rerun-if-changed=assets/infinity.rc");
    println!("cargo:rerun-if-changed=assets/infinity.ico");
    #[cfg(windows)]
    embed_resource::compile("assets/infinity.rc", embed_resource::NONE).manifest_optional().unwrap();
}
