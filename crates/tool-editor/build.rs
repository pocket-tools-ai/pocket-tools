fn main() {
    // A file added to a template is not seen by the macro that embeds them.
    println!("cargo:rerun-if-changed=../../templates");
}
