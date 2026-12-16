// Embeds assets/app.ico as the exe's icon (what Explorer, the Start menu and shortcuts show).
// Needs a MinGW `windres` on PATH; without one the build still works, just without the icon.
use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    let out = env::var("OUT_DIR").unwrap();
    let rc = Path::new(&out).join("icon.rc");
    let obj = Path::new(&out).join("icon.o");
    let ico = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/app.ico");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "/"))).unwrap();
    let ok = Command::new("windres").args(["--target=pe-x86-64", "-O", "coff", "-i"]).arg(&rc).arg("-o").arg(&obj)
        .status().map(|s| s.success()).unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=windres not found or failed; exe will have no icon");
    }
}
