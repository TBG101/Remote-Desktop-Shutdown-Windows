use std::sync::{Mutex, OnceLock};

use enigo::{Enigo, Settings};

static ENIGO: OnceLock<Mutex<Enigo>> = OnceLock::new();

pub fn get_enigo() -> &'static Mutex<Enigo> {
    ENIGO.get_or_init(|| {
        let instance = Enigo::new(&Settings::default()).unwrap_or_else(|err| {
            log::error!("Failed to initialize Enigo input controller: {err}");
            panic!("Failed to initialize Enigo input controller: {err}");
        });
        Mutex::new(instance)
    })
}
