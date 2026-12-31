//! Un exemplaire de chaque contrôle dans le simulateur, à comparer aux photos
//! du vrai iOS (`releve/LISEZMOI.md`).
//!
//! ```sh
//! cargo run -p nativeui-devtools --example galerie
//! ```

#[path = "../releve/galerie.rs"]
mod galerie;

use nativeui_devtools::simulator::{Options, Simulator};
use nativeui_platform::{Backend, Mutation};

fn main() {
    let device = std::env::var("NATIVEUI_SIMULATOR").unwrap_or("iphone".into());
    let mut options = Options::for_device(&device).expect("appareil inconnu");
    options.open = std::env::var("NATIVEUI_SIMULATOR_OPEN").as_deref() != Ok("0");
    let s = Simulator::start(options).expect("simulateur");
    galerie::build(&*s);
    s.apply(Mutation::Present { window: galerie::WINDOW });
    s.run();
}
