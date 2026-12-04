pub mod db;
pub mod topics;
pub mod works;

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running MyLarpList");
}
