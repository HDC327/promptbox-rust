use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/app.ico");
    let rc = out.join("app-icon.rc");
    let res = out.join("app-icon.res");
    fs::write(&rc, format!("101 ICON \"{}\"\n", icon.display().to_string().replace('\\', "\\\\"))).unwrap();
    let compiler = env::var_os("RC").map(PathBuf::from).or_else(|| {
        let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
        let mut versions: Vec<_> = fs::read_dir(sdk).ok()?.filter_map(Result::ok).map(|e| e.path().join("x64/rc.exe")).filter(|p| p.is_file()).collect();
        versions.sort();
        versions.pop()
    }).unwrap_or_else(|| PathBuf::from("rc.exe"));
    let status = Command::new(compiler).arg("/nologo").arg(format!("/fo{}", res.display())).arg(&rc).status().expect("Windows resource compiler unavailable");
    assert!(status.success(), "Windows icon resource compilation failed");
    println!("cargo:rustc-link-arg-bin=promptbox_rust={}", res.display());
}
