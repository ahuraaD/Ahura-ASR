fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if std::path::Path::new("icon.ico").exists() {
            embed_resource::compile("app.rc", embed_resource::NONE);
        }
    }
}
