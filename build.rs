use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=app-icon.png");

    #[cfg(windows)]
    {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
        let ico_path = out_dir.join("app-icon.ico");
        let png_path = PathBuf::from("app-icon.png");

        if png_path.exists() {
            let img = image::open(&png_path).expect("failed to open app-icon.png");
            img.resize_exact(256, 256, image::imageops::FilterType::Triangle)
                .save_with_format(&ico_path, image::ImageFormat::Ico)
                .expect("failed to save app-icon.ico");

            let mut res = winresource::WindowsResource::new();
            res.set_icon(ico_path.to_str().expect("invalid ico path"));
            res.set("ProductName", "Cenrust");
            res.set("FileDescription", "Cenrust — Spotlight-style Windows Launcher");
            res.set("CompanyName", "Cenrust");
            res.compile().expect("failed to compile Windows resources");
        }
    }
}
