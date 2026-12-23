//! Build script.
//!
//! * Embeds the PDFium runtime (vendor/pdfium/<os>/...) into the executable when it is present, so the
//!   release is a single portable `PdfStudio.exe` — the same "one file in publish/" policy as the Electron build.
//!   At first launch the library is extracted next to the per-user data folder and loaded from there.
//! * On Windows, attaches the application icon and version resource.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    let (folder, file) = match target_os.as_str() {
        "windows" => ("windows", "pdfium.dll"),
        "macos" => ("macos", "libpdfium.dylib"),
        _ => ("linux", "libpdfium.so"),
    };
    let lib = manifest.join("vendor").join("pdfium").join(folder).join(file);
    println!("cargo:rerun-if-changed={}", lib.display());
    println!("cargo:rustc-check-cfg=cfg(embedded_pdfium)");
    if lib.exists() && std::env::var("PDFSTUDIO_NO_EMBED_PDFIUM").is_err() {
        println!("cargo:rustc-cfg=embedded_pdfium");
        println!("cargo:rustc-env=PDFSTUDIO_PDFIUM_PATH={}", lib.display());
        println!("cargo:rustc-env=PDFSTUDIO_PDFIUM_NAME={file}");
        // Hashed here so the app does not have to hash the engine every time it starts.
        let digest = {
            use sha2::Digest;
            hex::encode(sha2::Sha256::digest(std::fs::read(&lib).expect("PDFium library")))
        };
        println!("cargo:rustc-env=PDFSTUDIO_PDFIUM_SHA={}", &digest[..16]);
    }

    if target_os == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(manifest.join("assets").join("pdf-studio.ico").to_str().unwrap());
        res.set("ProductName", "PDF Studio");
        res.set("FileDescription", "PDF Studio");
        res.set("CompanyName", "Jessie Albert Regualos");
        res.set("LegalCopyright", "Jessie Albert Regualos");
        res.set("OriginalFilename", "PdfStudio.exe");
        if let Err(error) = res.compile() {
            println!("cargo:warning=Could not embed the Windows icon resource: {error}");
        }
    }
}
