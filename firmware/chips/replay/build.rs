fn main() {
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg=-T{here}/an500.ld");
    println!("cargo:rerun-if-changed=an500.ld");
}
