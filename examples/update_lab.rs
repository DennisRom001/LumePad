//! Busca, descarga e instala con el mismo módulo que la app, sin ventana.
//! Se compila con las variables `LUMEPAD_TEST_*` y se copia junto a una copia de prueba.

use lume_pad::platform::update;

fn main() {
    match update::check() {
        Ok(Some(found)) => {
            println!("disponible: {}", found.version);
            if !std::env::args().any(|a| a == "--install") {
                return;
            }
            let bytes = update::download(&found, |_| {}).expect("descarga");
            println!("verificada: {} bytes", bytes.len());
            println!("instalar: {:?}", update::install(&found, bytes));
        }
        other => println!("{other:?} (compatible: {})", update::supported()),
    }
}
