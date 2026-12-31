#[path = "../src/unit_kind.rs"]
#[allow(dead_code)]
mod detection;

fn main() {
    let mode = std::env::args().nth(1);
    let fixture = match mode.as_deref() {
        Some("demo-nbt" | "demo-slow") => "System: QNX 6.5.0",
        Some("demo-evo" | "demo-id4" | "demo-id5" | "demo-id6") => "NBT EVO head unit",
        Some("demo-entrynav2") => "EntryNav2 head unit",
        Some("demo-unknown") => "Unknown system",
        _ => std::process::exit(2),
    };
    println!("progress:identify");
    if mode.as_deref() == Some("demo-slow") {
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    match detection::unit_kind(fixture) {
        Some(detection::Unit::Nbt) => println!("result:nbt"),
        Some(detection::Unit::EntryNav2) => println!("result:entrynav2"),
        Some(detection::Unit::Evo) => match mode.as_deref() {
            Some("demo-id4") => println!("result:id4"),
            Some("demo-id5") => println!("result:id5"),
            Some("demo-id6") => println!("result:id6"),
            _ => println!("result:unsupported"),
        },
        Some(_) => println!("result:unsupported"),
        None => std::process::exit(1),
    }
}
