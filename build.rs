fn main() {
    println!("cargo:rerun-if-changed=resource.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let res = format!("{out_dir}/resource.o");
    let windres = if target.contains("gnu") {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };
    let status = std::process::Command::new(windres)
        .args(["resource.rc", "-O", "coff", "-o", &res])
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={res}");
        }
        _ => {
            println!("cargo:warning=windres failed; building without embedded icon");
        }
    }
}
