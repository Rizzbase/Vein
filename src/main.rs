mod bridge;
mod css;
mod dom;
mod html;
mod image;
mod layout;
mod nav;
mod net;
mod render;
mod shell;
mod window;
use std::process::ExitCode;
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut shell_mode = false;
    let mut window_mode = false;
    let mut window_seconds: Option<f32> = None;
    let mut proof_mode = false;
    let mut width = 800.0f32;
    let mut scroll = 0.0f32;
    let mut positional: Vec<String> = vec![];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--shell" => shell_mode = true,
            "--window" => window_mode = true,
            "--window-seconds" => {
                i += 1;
                window_seconds = args.get(i).and_then(|s| s.parse().ok());
                window_mode = true;
            }
            "--proof" => proof_mode = true,
            "--width" => {
                i += 1;
                width = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(800.0);
            }
            "--scroll" => {
                i += 1;
                scroll = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            }
            "--help" | "-h" => {
                println!("vein [--shell|--window|--proof] [--window-seconds N] [--width N] <file.html|http(s)://url> [out.svg|out.ppm]");
                println!("https via rustls with certificate verification; --window opens a real OS window");
                return ExitCode::SUCCESS;
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    let input = positional
        .get(0)
        .map(|s| s.as_str())
        .unwrap_or("examples/hello.html");
    let output = positional
        .get(1)
        .map(|s| s.as_str())
        .unwrap_or("vein-proof.svg");
    if proof_mode {
        // Headless chrome plus page frame, same paint as the OS window.
        let mut browser = window::Browser::new(input);
        browser.perform_pending(width as usize);
        if let Some(page) = &browser.page {
            println!("{}", page.images.summary());
            for img in page.root.all_images() {
                println!(
                    "image rect x={:.0} y={:.0} w={:.0} h={:.0} loaded={} alt={:?} src={}",
                    img.x, img.y, img.w, img.h, img.loaded, img.alt, img.src
                );
            }
            let links = page.root.all_links();
            println!("proof page: {} title {:?}", page.url, page.title);
            for l in &links {
                println!(
                    "link rect x={:.0} y={:.0} w={:.0} h={:.0} href={} text={:?}",
                    l.x, l.y, l.w, l.h, l.href, l.text
                );
            }
            println!("links: {}", links.len());
        }
        println!("status: {}", browser.status);
        browser.scroll = scroll;
        let frame = window::paint_browser(&browser, width as usize, 700);
        if let Err(e) = std::fs::write(output, frame.to_ppm()) {
            eprintln!("cannot write {output}: {e}");
            return ExitCode::FAILURE;
        }
        println!(
            "rendered: {output} (chrome framebuffer {}x700)",
            width as usize
        );
        return ExitCode::SUCCESS;
    }
    if window_mode {
        println!("opening Vein window: {input}");
        return match window::run(input, window_seconds) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let (source, address) = if input.starts_with("http://") || input.starts_with("https://") {
        match net::fetch(input) {
            Ok(r) => {
                println!(
                    "fetched: {} status {} type {} redirects {} bytes {}",
                    r.final_url.display(),
                    r.status,
                    r.content_type,
                    r.redirects,
                    r.body.len()
                );
                if r.status >= 400 {
                    eprintln!("http status {}", r.status);
                    return ExitCode::FAILURE;
                }
                (r.body, r.final_url.display())
            }
            Err(e) => {
                eprintln!("fetch failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        match std::fs::read_to_string(input) {
            Ok(s) => (s, input.to_string()),
            Err(e) => {
                eprintln!("cannot read {input}: {e}");
                return ExitCode::FAILURE;
            }
        }
    };
    let doc = html::parse(&source);
    let title = doc
        .find("title")
        .map(|t| t.text())
        .unwrap_or_else(|| "untitled".into());
    let scripts = bridge::count_scripts(&doc);
    let images = image::load_images(&doc, &address);
    println!("{}", images.summary());
    let root = layout::layout_with_images(&doc, width, &address, &images);
    let svg = if shell_mode {
        let win = shell::Window::new(width, 700.0, shell::Tab::new(&address, &title));
        win.paint_svg(&root)
    } else {
        render::svg(&root)
    };
    if output.ends_with(".ppm") {
        let frame = window::paint(&root, width as usize, 700, 0.0);
        if let Err(e) = std::fs::write(output, frame.to_ppm()) {
            eprintln!("cannot write {output}: {e}");
            return ExitCode::FAILURE;
        }
        println!("Vein proof 0.0.6 by Rizzbase");
        println!("title: {title}");
        println!("rendered: {output} (framebuffer {}x700)", width as usize);
        println!("scripts found: {scripts} (not executed, null engine)");
        return ExitCode::SUCCESS;
    }
    if let Err(e) = std::fs::write(output, &svg) {
        eprintln!("cannot write {output}: {e}");
        return ExitCode::FAILURE;
    }
    let mut dump = String::new();
    render::dump(&root, 0, &mut dump);
    println!("Vein proof 0.0.6 by Rizzbase");
    println!("title: {title}");
    print!("{dump}");
    println!("rendered: {output} ({} bytes)", svg.len());
    println!("scripts found: {scripts} (not executed, null engine)");
    println!("honest limit: no JavaScript execution, no Servo or SpiderMonkey integration yet");
    ExitCode::SUCCESS
}
