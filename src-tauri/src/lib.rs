pub mod backup;
pub mod db;
pub mod settings;
pub mod topics;
pub mod works;

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running MyLarpList");
}
