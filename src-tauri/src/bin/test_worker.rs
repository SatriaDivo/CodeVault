use codevault_lib::db::connection::get_db_path;
use codevault_lib::engines::scanner::worker::{
    ScanCompletePayload, ScanProgressPayload, ScanWorker,
};
use rusqlite::Connection;
use std::sync::{atomic::AtomicBool, Arc};

fn main() {
    let db_path = get_db_path();
    let conn = Connection::open(&db_path).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));

    let root = "D:\\Tugas Kuliah";
    println!("Scanning: {}", root);
    match ScanWorker::run_scan(None, &conn, root, false, cancel) {
        Ok(res) => {
            println!("Projects found: {}", res.total_projects);
        }
        Err(e) => {
            println!("Error: {}", e);
        }
    }
}
