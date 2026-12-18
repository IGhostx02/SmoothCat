// Embeds assets/app.ico as the exe's icon (what Explorer, the Start menu and shortcuts show) and
// the details in its Properties window (name, version, publisher).
// Needs a MinGW `windres` on PATH; without one the build still works, just without both.
use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    let out = env::var("OUT_DIR").unwrap();
    let rc = Path::new(&out).join("icon.rc");
    let obj = Path::new(&out).join("icon.o");
    let ico = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/app.ico");
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let nums = format!("{},0", v.split('-').next().unwrap().replace('.', ","));
    let info = [
        ("CompanyName", "IGhostx02"),
        ("FileDescription", "SmoothCat"), // the name Task Manager shows
        ("FileVersion", &v),
        ("InternalName", "smoothcat"),
        ("LegalCopyright", "IGhostx02, MIT License"),
        ("OriginalFilename", "smoothcat.exe"),
        ("ProductName", "SmoothCat"),
        ("ProductVersion", &v),
    ]
    .map(|(k, v)| format!("VALUE \"{k}\", \"{v}\"\n"))
    .concat();
    let ico = ico.display().to_string().replace('\\', "/");
    std::fs::write(&rc, format!(
        "1 ICON \"{ico}\"\n1 VERSIONINFO\nFILEVERSION {nums}\nPRODUCTVERSION {nums}\nFILEOS 0x40004\nFILETYPE 1\n\
         BEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904B0\"\nBEGIN\n{info}END\nEND\n\
         BLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n"
    )).unwrap();
    let ok = Command::new("windres").args(["--target=pe-x86-64", "-O", "coff", "-i"]).arg(&rc).arg("-o").arg(&obj)
        .status().map(|s| s.success()).unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=windres not found or failed; exe will have no icon or version details");
    }
}
