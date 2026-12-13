fn main() {
    println!("cargo:rerun-if-changed=capabilities");
    println!("cargo:rerun-if-changed=../ui");
    let pattern = if std::env::var("PROFILE").as_deref() == Ok("release") {
        "./capabilities/*.json"
    } else {
        "./capabilities/**/*.json"
    };
    let attrs = tauri_build::Attributes::new().capabilities_path_pattern(pattern);
    tauri_build::try_build(attrs).expect("failed to run tauri-build");
}
