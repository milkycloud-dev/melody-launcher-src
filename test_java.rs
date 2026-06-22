use std::fs;
use std::path::{Path, PathBuf};

fn find_java_bin(base: &Path) -> Option<PathBuf> {
    let bin_name = "java.exe";
    let candidates = [
        base.join("bin").join(bin_name),
        base.join("jre").join("bin").join(bin_name),
        base.join("Contents").join("Home").join("bin").join(bin_name),
    ];
    for candidate in &candidates {
        if candidate.is_file() { return Some(candidate.clone()); }
    }
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() { continue; }
            let nested = [
                path.join("bin").join(bin_name),
                path.join("jre").join("bin").join(bin_name),
                path.join("Contents").join("Home").join("bin").join(bin_name),
            ];
            for candidate in &nested {
                if candidate.is_file() { return Some(candidate.clone()); }
            }
        }
    }
    None
}

fn main() {
    let app_data = std::env::var("APPDATA").unwrap();
    let dest_dir = Path::new(&app_data).join("NoteBuns").join("runtime").join("java");
    
    let marker_file = dest_dir.join(".version_hash");
    let saved_hash = fs::read_to_string(&marker_file).unwrap_or_else(|_| "NOT_FOUND".to_string());
    println!("Saved hash: {}", saved_hash);
    
    let java_bin = find_java_bin(&dest_dir);
    println!("Java bin: {:?}", java_bin);
}
