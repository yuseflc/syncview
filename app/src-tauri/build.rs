//! Prepara los recursos de la ventana y del instalador.

fn main() {
    println!("cargo:rerun-if-env-changed=SYNCVIEW_SERVER");
    tauri_build::build();
}
