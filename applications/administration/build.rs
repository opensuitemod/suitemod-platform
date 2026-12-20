fn main() {
    println!("cargo::rerun-if-changed=database/lending");
    println!("cargo::rerun-if-changed=database/migrations");
}
