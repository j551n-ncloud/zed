// Local patch: rust-embed fixes the list of asset files when this crate
// compiles, so a new file under assets/ (for example a bundled theme) was
// missing until the crate rebuilt for some other reason. Cargo reruns this
// script, and then rebuilds the crate, when anything below assets/ changes.
fn main() {
    println!("cargo::rerun-if-changed=../../assets");
}
