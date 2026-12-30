use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=app-icon.png");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let png_path = PathBuf::from("app-icon.png");

    if png_path.exists() {
        let img = image::open(&png_path).expect("failed to open app-icon.png");

        // Downscale the embedded runtime icon (window/tray) to 64x64 to save ~100 KB in the binary.
        let runtime_png = out_dir.join("app-icon-runtime.png");
        img.resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
            .save_with_format(&runtime_png, image::ImageFormat::Png)
            .expect("failed to save app-icon-runtime.png");

        #[cfg(windows)]
        {
            let ico_path = out_dir.join("app-icon.ico");
            img.resize_exact(256, 256, image::imageops::FilterType::Triangle)
                .save_with_format(&ico_path, image::ImageFormat::Ico)
                .expect("failed to save app-icon.ico");

            let mut res = winresource::WindowsResource::new();
            res.set_icon(ico_path.to_str().expect("invalid ico path"));
            res.set("ProductName", "Cenrust");
            res.set(
                "FileDescription",
                "Cenrust — Spotlight-style Windows Launcher",
            );
            res.set("CompanyName", "Cenrust");
            res.compile().expect("failed to compile Windows resources");
        }
    }
}
