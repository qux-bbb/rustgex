fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    println!("cargo:rerun-if-changed=rustgex.rc");
    #[cfg(target_os = "windows")]
    {
        // Resource id 1 is what GPUI's Windows platform loads for the window
        // class icon (LoadImageW(module, MAKEINTRESOURCE(1), IMAGE_ICON, ...)).
        embed_resource::compile("rustgex.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to embed rustgex.ico");
    }
}
