//! Prints every Vulkan device and whether Vide can use it.
//!
//! Run with `cargo run -p vide-vulkan --example gpu_info`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let adapters = match vide_vulkan::enumerate_adapters() {
        Ok(adapters) => adapters,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    for a in &adapters {
        let status = if a.is_supported() {
            "supported"
        } else {
            "unsupported"
        };
        println!("{status}: {a}");
        println!("  max texture size: {}", a.max_texture_size);
        println!("  {:?}", a.descriptor_indexing);
        if !a.is_supported() {
            println!("  missing: {}", a.missing.join(", "));
        }
    }
    if adapters.iter().any(|a| a.is_supported()) {
        ExitCode::SUCCESS
    } else {
        eprintln!("no supported device");
        ExitCode::FAILURE
    }
}
