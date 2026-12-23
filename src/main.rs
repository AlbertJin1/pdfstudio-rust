#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    // Single portable EXE: panics are written to the data folder so issues can be diagnosed in the field.
    std::panic::set_hook(Box::new(|info| {
        let message = format!("{} | {info}\n", chrono::Utc::now().to_rfc3339());
        let path = pdfstudio::paths::file("crash.log");
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| std::io::Write::write_all(&mut f, message.as_bytes()));
        eprintln!("{message}");
    }));
    // An installed version 3 starts this build once to put it in its own place.
    if pdfstudio::update::finish_for_previous() {
        return;
    }
    pdfstudio::instance::identify();
    if !pdfstudio::instance::claim() {
        return;
    }
    pdfstudio::update::clean_up();
    if let Err(error) = pdfstudio::ui::run() {
        eprintln!("PDF Studio could not start: {error}");
        std::process::exit(1);
    }
}
