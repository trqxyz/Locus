fn main() {
    // the token table is compiled in; an empty one builds an exe that can't open binary (most) saves
    println!("cargo:rerun-if-changed=../assets/hoi4.tokens");
    let size = std::fs::metadata("../assets/hoi4.tokens").map(|m| m.len()).unwrap_or(0);
    if size < 1000 {
        panic!("assets/hoi4.tokens is missing or empty ({size} bytes): binary saves would not open. See README, \"Building from source\".");
    }
    tauri_build::build()
}
