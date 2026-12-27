fn main() {
    #[cfg(target_os = "macos")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
            let output = std::process::Command::new("clang")
                .arg("--print-file-name=libclang_rt.osx.a")
                .output();
            if let Ok(output) = output {
                if output.status.success() {
                    let path_str = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                    let path = std::path::Path::new(&path_str);
                    if path.exists() {
                        if let Some(parent) = path.parent() {
                            // ort-sys's CoreML objects reference ___isPlatformVersionAtLeast.
                            println!("cargo:rustc-link-search=native={}", parent.display());
                            println!("cargo:rustc-link-lib=static=clang_rt.osx");
                        }
                    }
                }
            }
        }
    }
}
