use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/gameshelf.ico");
    println!("cargo:rerun-if-changed=assets/gameshelf.rc");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out_dir.join("gameshelf_res.o");
    let status = Command::new("windres")
        .args(["assets/gameshelf.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={}", obj.display());
        }
        Ok(s) => {
            println!("cargo:warning=windres exited with status {s}; exe icon not embedded");
        }
        Err(e) => {
            println!("cargo:warning=windres not available ({e}); exe icon not embedded");
        }
    }
}
