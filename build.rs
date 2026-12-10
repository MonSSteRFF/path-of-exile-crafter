use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/pc.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    let resource = out.join("pc.res");
    fs::copy("assets/pc.ico", out.join("pc.ico")).unwrap();
    fs::write(out.join("pc.rc"), "1 ICON \"pc.ico\"\n").unwrap();
    let status = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo", "pc.res", "pc.rc"])
        .status()
        .expect("Windows SDK resource compiler");
    assert!(status.success(), "Could not compile the application icon");
    println!(
        "cargo:rustc-link-arg-bin=poe_crafter={}",
        resource.display()
    );
}
