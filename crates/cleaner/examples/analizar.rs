//! Muestra qué limpiaría cada regla en este equipo, sin borrar nada.

use midiskscope_cleaner::{analyze, rules_for_this_system, Places};
use midiskscope_core::{ByteSize, CancelToken};

fn main() {
    let start = std::time::Instant::now();
    let found = analyze(
        &rules_for_this_system(),
        &Places::for_this_system(),
        std::time::SystemTime::now(),
        &CancelToken::new(),
    );
    for analysis in found {
        println!(
            "{:<15} {:>9} {:>8} archivos  abierta: {:?}  desconocido: {}",
            analysis.rule.id,
            ByteSize(analysis.size()).format(','),
            analysis.files(),
            analysis.open_app,
            analysis.is_unknown,
        );
        for unit in analysis.units.iter().take(4) {
            println!("    {}", unit.path.display());
        }
    }
    println!("{:?}", start.elapsed());
}
