use std::{fs, io::Write, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets/infinity.rc");
    println!("cargo:rerun-if-changed=assets/infinity.ico");
    #[cfg(windows)]
    embed_resource::compile("assets/infinity.rc", embed_resource::NONE).manifest_optional().unwrap();
    pack_recomps();
}

/// Junta os projetos de `assets/recomps` em uma lista só e comprime; `src/recomps.rs` a embute no executável.
fn pack_recomps() {
    const FOLDER: &str = "assets/recomps";
    println!("cargo:rerun-if-changed={FOLDER}");
    let mut files: Vec<_> = fs::read_dir(FOLDER).unwrap().map(|entry| entry.unwrap().path()).collect();
    files.sort();
    let projects: Vec<serde_json::Value> = files
        .iter()
        .map(|file| {
            let text = fs::read_to_string(file).unwrap();
            let mut project: serde_json::Value =
                serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            project["id"] = file.file_stem().unwrap().to_str().unwrap().into();
            project
        })
        .collect();
    let target = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("recomps.bin");
    let mut packed = flate2::write::DeflateEncoder::new(fs::File::create(target).unwrap(), flate2::Compression::best());
    packed.write_all(&serde_json::to_vec(&projects).unwrap()).unwrap();
    packed.finish().unwrap();
}
