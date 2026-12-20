fn main() {
    slint_build::compile("ui/app.slint").unwrap();
    println!("cargo:rerun-if-changed=assets/CReamWallet.ico");
    println!("cargo:rerun-if-changed=assets/CReamWallet.png");
    println!("cargo:rerun-if-changed=assets/app.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon();
    }
}

#[cfg(windows)]
fn embed_windows_icon() {
    let sdk_root = std::env::var_os("ProgramFiles(x86)")
        .or_else(|| std::env::var_os("ProgramFiles"))
        .map(std::path::PathBuf::from)
        .expect("Program Files directory is not set")
        .join("Windows Kits/10/bin");
    let mut resource_compilers = std::fs::read_dir(sdk_root)
        .expect("Windows SDK is required to embed the application icon")
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let version = entry.file_name().to_string_lossy().to_string();
            let numeric_version = version
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            let compiler = entry.path().join("x64/rc.exe");
            compiler.is_file().then_some((numeric_version, compiler))
        })
        .collect::<Vec<_>>();
    resource_compilers.sort_by(|left, right| left.0.cmp(&right.0));
    let compiler = resource_compilers
        .pop()
        .map(|(_, path)| path)
        .expect("Windows SDK resource compiler (rc.exe) was not found");
    let manifest_dir = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let assets = manifest_dir.join("assets");
    let output =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("creamwallet-icon.res");
    let status = std::process::Command::new(compiler)
        .args(["/nologo", "/fo"])
        .arg(&output)
        .arg("app.rc")
        .current_dir(&assets)
        .status()
        .expect("failed to run Windows SDK resource compiler");
    assert!(status.success(), "rc.exe failed to compile assets/app.rc");
    println!("cargo:rustc-link-arg={}", output.display());
}

#[cfg(not(windows))]
fn embed_windows_icon() {}
