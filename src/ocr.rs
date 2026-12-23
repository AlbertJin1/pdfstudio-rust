//! Optical character recognition on this computer (never a cloud service): Tesseract when it is installed,
//! otherwise the recognizer built into Windows 10 and 11.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Result, anyhow};
use image::DynamicImage;

pub fn tesseract_path() -> Option<PathBuf> {
    let mut extra = vec![PathBuf::from("C:\\Program Files\\Tesseract-OCR"), PathBuf::from("C:\\Program Files (x86)\\Tesseract-OCR"), crate::paths::data_dir().join("ocr")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        extra.push(PathBuf::from(local).join("Programs").join("Tesseract-OCR"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            extra.push(dir.join("ocr"));
            extra.push(dir.join("resources").join("ocr"));
        }
    }
    crate::util::find_program(&["tesseract.exe", "tesseract"], &extra)
}

pub fn available() -> bool {
    tesseract_path().is_some() || !windows_languages().is_empty()
}

/// Language tags of the Windows recognizer. Asked once: it takes a PowerShell start to find out.
fn windows_languages() -> &'static [String] {
    static LANGUAGES: OnceLock<Vec<String>> = OnceLock::new();
    LANGUAGES.get_or_init(|| {
        let script = "$null=[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]; [Windows.Media.Ocr.OcrEngine]::AvailableRecognizerLanguages | ForEach-Object LanguageTag";
        let Ok(output) = powershell(script).output() else { return Vec::new() };
        String::from_utf8_lossy(&output.stdout).lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains(' ')).map(String::from).collect()
    })
}

fn powershell(script: &str) -> std::process::Command {
    let mut cmd = crate::util::command("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    cmd
}

/// The image path and language arrive as environment variables, so no file name is ever parsed as script.
const WINDOWS_OCR: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Foundation,ContentType=WindowsRuntime]
$null = [Windows.Storage.StorageFile,Windows.Foundation,ContentType=WindowsRuntime]
$null = [Windows.Globalization.Language,Windows.Foundation,ContentType=WindowsRuntime]
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Wait-Result($op, [Type]$type) { $task = $asTask.MakeGenericMethod($type).Invoke($null, @($op)); $null = $task.Wait(-1); $task.Result }
$file = Wait-Result ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:PDFSTUDIO_OCR_IMAGE)) ([Windows.Storage.StorageFile])
$stream = Wait-Result ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Wait-Result ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Wait-Result ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = $null
try { $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage([Windows.Globalization.Language]::new($env:PDFSTUDIO_OCR_LANG)) } catch {}
if (-not $engine) { $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages() }
$result = Wait-Result ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
$result.Lines | ForEach-Object { $_.Text }
"#;

fn recognize_windows(input: &Path, lang: &str) -> Result<String> {
    let output = powershell(WINDOWS_OCR)
        .env("PDFSTUDIO_OCR_IMAGE", input)
        .env("PDFSTUDIO_OCR_LANG", lang)
        .output()
        .map_err(|e| anyhow!("Could not start Windows text recognition: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("OCR failed: {}", err.lines().find(|l| !l.trim().is_empty()).unwrap_or("unknown error")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_start_matches('\u{feff}').replace('\r', "").trim().to_string())
}

/// The chosen language if it is installed, otherwise English or whatever there is.
pub fn preferred(chosen: &str) -> String {
    let all = languages();
    let same = all.iter().find(|l| *l == chosen);
    same.or_else(|| all.iter().find(|l| l.to_lowercase().starts_with("en"))).or(all.first()).cloned().unwrap_or_else(|| chosen.to_string())
}

pub fn language_label(code: &str) -> String {
    let known = [
        ("eng", "English"),
        ("fil", "Filipino"),
        ("tgl", "Tagalog"),
        ("ceb", "Cebuano"),
        ("chi_sim", "Chinese (Simplified)"),
        ("chi_tra", "Chinese (Traditional)"),
        ("jpn", "Japanese"),
        ("kor", "Korean"),
        ("fra", "French"),
        ("deu", "German"),
        ("spa", "Spanish"),
        ("ita", "Italian"),
        ("por", "Portuguese"),
        ("ara", "Arabic"),
        ("hin", "Hindi"),
        ("rus", "Russian"),
        ("vie", "Vietnamese"),
        ("tha", "Thai"),
        ("ind", "Indonesian"),
        ("msa", "Malay"),
    ];
    // Windows recognizer tags look like "en-US"; name them by their language part.
    let primary = code.split('-').next().unwrap_or(code);
    let short = [("en", "eng"), ("fil", "fil"), ("zh", "chi_sim"), ("ja", "jpn"), ("ko", "kor"), ("fr", "fra"), ("de", "deu"), ("es", "spa"), ("it", "ita"), ("pt", "por"), ("ar", "ara"), ("hi", "hin"), ("ru", "rus"), ("vi", "vie"), ("th", "tha"), ("id", "ind"), ("ms", "msa")];
    if code != primary
        && let Some((_, long)) = short.iter().find(|(s, _)| *s == primary)
        && let Some((_, label)) = known.iter().find(|(c, _)| c == long)
    {
        return format!("{label} ({code})");
    }
    known.iter().find(|(c, _)| *c == code).map(|(_, l)| l.to_string()).unwrap_or_else(|| code.to_string())
}

/// Installed language packs (excluding the internal `osd` model).
pub fn languages() -> Vec<String> {
    let Some(exe) = tesseract_path() else { return windows_languages().to_vec() };
    let Ok(output) = crate::util::command(exe).arg("--list-langs").output() else { return Vec::new() };
    let text = String::from_utf8_lossy(&output.stdout).to_string() + &String::from_utf8_lossy(&output.stderr);
    let mut langs: Vec<String> = text
        .lines()
        .skip_while(|l| !l.to_lowercase().contains("list of available languages"))
        .skip(1)
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && l != "osd" && !l.contains(' '))
        .collect();
    langs.sort_by_key(|l| if l == "eng" { String::new() } else { l.clone() });
    langs
}

/// Prepares a photo/scan for recognition: grayscale and upscaled when small.
pub fn preprocess(image: &DynamicImage) -> DynamicImage {
    let gray = image.to_luma8();
    let (w, h) = gray.dimensions();
    let longest = w.max(h);
    let gray = if longest < 1600 {
        let k = (1600.0 / longest as f32).min(3.0);
        image::imageops::resize(&gray, (w as f32 * k) as u32, (h as f32 * k) as u32, image::imageops::FilterType::CatmullRom)
    } else {
        gray
    };
    DynamicImage::ImageLuma8(gray)
}

/// Recognizes text in an image. `lang` is a Tesseract language string such as `eng` or `eng+fil`, or a
/// Windows tag such as `en-US`, matching whatever [`languages`] listed.
pub fn recognize(image: &DynamicImage, lang: &str) -> Result<String> {
    let dir = std::env::temp_dir().join(format!("pdfstudio-ocr-{}-{}", std::process::id(), rand::random::<u32>()));
    std::fs::create_dir_all(&dir)?;
    let input = dir.join("page.png");
    let mut prepared = preprocess(image);
    if prepared.width().max(prepared.height()) > 4000 {
        prepared = prepared.resize(4000, 4000, image::imageops::FilterType::CatmullRom);
    }
    let result = prepared.save(&input).map_err(anyhow::Error::from).and_then(|()| match tesseract_path() {
        Some(exe) => recognize_tesseract(&exe, &input, lang),
        None => recognize_windows(&input, lang),
    });
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn recognize_tesseract(exe: &Path, input: &Path, lang: &str) -> Result<String> {
    let output = crate::util::command(exe)
        .arg(input)
        .arg("stdout")
        .args(["-l", if lang.trim().is_empty() { "eng" } else { lang }, "--psm", "3"])
        .output()
        .map_err(|e| anyhow!("Could not start Tesseract: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("OCR failed: {}", err.lines().find(|l| !l.trim().is_empty()).unwrap_or("unknown error")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).replace('\u{c}', "").trim().to_string())
}
