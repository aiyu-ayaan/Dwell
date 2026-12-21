// A new migration file must cause a rebuild, because the files are compiled in.
fn main() { println!("cargo:rerun-if-changed=migrations"); }
