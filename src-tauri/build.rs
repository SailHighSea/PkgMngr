fn main() {
    println!("cargo:rerun-if-env-changed=PKGMNGR_BUILD");
    println!("cargo:rerun-if-changed=icons"); // else a new icon is not put into the exe
    tauri_build::build()
}
