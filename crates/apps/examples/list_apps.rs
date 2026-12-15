//! Lista las aplicaciones de este equipo, las más grandes primero. Solo lee.

use midiskscope_apps::{Inventory, SystemInventory};
use midiskscope_core::CancelToken;

fn main() {
    let mut apps = SystemInventory.load(&CancelToken::new());
    apps.sort_by_key(|app| std::cmp::Reverse(app.size.unwrap_or(0)));
    println!("{} aplicaciones", apps.len());
    for app in apps.iter().take(15) {
        println!(
            "{:<32} {:<16} {:>12?} {:<8} {:?} {:?}",
            app.name,
            app.version,
            app.size,
            app.source.name(),
            app.installed,
            app.uninstall
        );
    }
}
