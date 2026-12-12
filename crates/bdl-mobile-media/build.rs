fn main() {
    println!("cargo:rerun-if-env-changed=BDL_ANDROID_MEDIA_DIR");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let root = std::env::var_os("BDL_ANDROID_MEDIA_DIR")
            .expect("Set BDL_ANDROID_MEDIA_DIR to the output of scripts/build-android-media.sh");
        let libraries = std::path::Path::new(&root).join("jniLibs/arm64-v8a");
        let media = libraries.join("libbdl_media.so");
        assert!(media.is_file(), "Missing {}", media.display());
        println!("cargo:rerun-if-changed={}", media.display());
        println!("cargo:rustc-link-search=native={}", libraries.display());
        println!("cargo:rustc-link-lib=dylib=bdl_media");
    }
    tauri_plugin::Builder::new(&[])
        .android_path("android")
        .try_build()
        .expect("failed to build Android mobile media plugin");
}
