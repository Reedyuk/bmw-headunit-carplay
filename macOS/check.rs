#[path = "../src/unit_kind.rs"]
#[allow(dead_code)]
mod detection;

fn main() {
    let mode = std::env::args().nth(1);
    let fixture = match mode.as_deref() {
        Some("demo-nbt" | "demo-slow") => "System: QNX 6.5.0",
        Some("demo-unknown") => "Unknown system",
        _ => std::process::exit(2),
    };
    println!("progress:identify");
    if mode.as_deref() == Some("demo-slow") {
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    if detection::unit_kind(fixture) != Some(detection::Unit::Nbt) {
        std::process::exit(1);
    }
    println!("result:nbt");
}
