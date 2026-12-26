fn main() {
    // A file added to the blank tool is not seen by the macro that embeds it.
    println!("cargo:rerun-if-changed=../../blank-tool");
}
