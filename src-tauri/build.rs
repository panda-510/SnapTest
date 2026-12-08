fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=native/macos_ocr.m");
        println!("cargo:rerun-if-changed=native/macos_capture.m");
        cc::Build::new()
            .file("native/macos_ocr.m")
            .file("native/macos_capture.m")
            .flag("-fobjc-arc")
            .compile("snaptest_macos_native");
        println!("cargo:rustc-link-lib=framework=Vision");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,ScreenCaptureKit");
    }

    tauri_build::build()
}
