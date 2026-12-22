fn main() {
    println!("cargo:rerun-if-env-changed=PKGMNGR_BUILD");
    tauri_build::build()
}
