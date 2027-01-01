//! Gathers the libraries the app is built from, with their licences.

fn main() {
    let target = std::env::var("TARGET").expect("cargo says what it builds for");
    let mut list = licence_list::List::default();
    list.crates("Cargo.toml", &["aperio-remarkable"], &target);
    list.write();
}
