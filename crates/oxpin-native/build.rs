fn main() {
    println!("cargo:rerun-if-changed=native");
    let mut build = cc::Build::new();
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => {
            let packages = [
                "pangocairo",
                "x11",
                "xrandr",
                "atspi-2",
                "libportal",
                "xext",
                "xtst",
                "libsecret-1",
                "tesseract",
            ];
            let flags = std::process::Command::new("pkg-config")
                .args(["--cflags", "--libs"])
                .args(packages)
                .output()
                .expect("pkg-config required");
            assert!(
                flags.status.success(),
                "{}",
                String::from_utf8_lossy(&flags.stderr)
            );
            for flag in String::from_utf8_lossy(&flags.stdout).split_whitespace() {
                if let Some(name) = flag.strip_prefix("-l") {
                    println!("cargo:rustc-link-lib={name}");
                } else if let Some(dir) = flag.strip_prefix("-L") {
                    println!("cargo:rustc-link-search={dir}");
                } else {
                    build.flag(flag);
                }
            }
            println!("cargo:rerun-if-env-changed=OXPIN_ORT_INCLUDE");
            if let Some(path) = std::env::var_os("OXPIN_ORT_INCLUDE") {
                build.include(path).define("OXPIN_ORT", None);
            }
            build
                .file("native/reader.c")
                .file("native/linux.c")
                .compile("oxpin_host");
        }
        Ok("macos") => {
            for name in [
                "AppKit",
                "ApplicationServices",
                "CoreGraphics",
                "ScreenCaptureKit",
                "Vision",
                "Security",
            ] {
                println!("cargo:rustc-link-lib=framework={name}");
            }
            build
                .flag("-fobjc-arc")
                .flag("-fblocks")
                .file("native/mac.m")
                .compile("oxpin_host");
        }
        _ => {}
    }
}
