use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/nucleo.rc");
    println!("cargo:rerun-if-changed=assets/nucleo.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let assets = manifest.join("assets");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let object = out_dir.join("nucleo-resource.o");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());

    match Command::new(&windres)
        .current_dir(&assets)
        .args(["nucleo.rc", "-O", "coff", "-o"])
        .arg(&object)
        .status()
    {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg={}", object.display());
        }
        Ok(status) => {
            println!("cargo:warning=windres termino con error ({status}); el ejecutable no llevara icono");
        }
        Err(error) => {
            println!("cargo:warning=no se encontro windres ({error}); el ejecutable no llevara icono");
        }
    }
}
