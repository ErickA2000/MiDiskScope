//! Muestra lo que lee el crate de Docker: `cargo run -p midiskscope-docker --example docker_df`.

use midiskscope_docker::{DockerEngine, Engine};

fn main() {
    let engine = DockerEngine::default();
    println!("Disponibilidad: {:?}", engine.availability());
    match engine.snapshot() {
        Ok(snapshot) => {
            println!("{:#?}", snapshot.totals);
            for image in &snapshot.images {
                println!(
                    "imagen {} {} {} B (compartido {:?}) usada por {:?}",
                    image.name(),
                    image.short_id(),
                    image.size,
                    image.shared_size,
                    image.used_by
                );
            }
            for container in &snapshot.containers {
                println!(
                    "contenedor {} {:?} {} B",
                    container.name, container.state, container.size
                );
            }
            for volume in &snapshot.volumes {
                println!(
                    "volumen {} {:?} B enlaces {:?}",
                    volume.name, volume.size, volume.links
                );
            }
            println!("caché de build: {} entradas", snapshot.build_cache.len());
        }
        Err(error) => println!("Error: {error}"),
    }
}
