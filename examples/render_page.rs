//! Dev tool: render one page of a PDF to PNG.  cargo run --release --example render_page -- in.pdf 0 out.png [password]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let index: usize = args[2].parse().unwrap();
    let img = pdfstudio::pdf::render::render_bytes_page(&bytes, args.get(4).map(|s| s.as_str()), index, 900).unwrap();
    img.save(&args[3]).unwrap();
}
