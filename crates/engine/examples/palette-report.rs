//! Writes `palettes/<name>.md` for every shipped palette: names, numbers,
//! contrast and each role's choice. Run it after changing a palette, its
//! `.tags` file or `palettes/roles`; a test fails while a report is stale.

use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../palettes");
    for palette in engine::palette::builtin() {
        let path = dir.join(format!("{}.md", palette.name));
        let text = engine::palette::report(&engine::palette::theme(&palette.name));
        std::fs::write(&path, text).expect("write report");
        println!("wrote {}", path.display());
    }
}
