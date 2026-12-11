fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let def_path = format!("{}\\sdl2_proxy.def", manifest_dir);
    println!("cargo:rerun-if-changed={}", def_path);

    let content = std::fs::read_to_string(&def_path).expect("read sdl2_proxy.def");
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some((name, _)) = trimmed.split_once('=') {
            println!("cargo:rustc-cdylib-link-arg=/EXPORT:{}", name.trim());
        }
    }
}
