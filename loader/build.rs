fn main() {
    println!("cargo:rerun-if-env-changed=RUSTYPE_ICON_RES");
    if let Ok(resource) = std::env::var("RUSTYPE_ICON_RES") {
        println!("cargo:rerun-if-changed={resource}");
        println!("cargo:rustc-link-arg-cdylib={resource}");
    }
}
