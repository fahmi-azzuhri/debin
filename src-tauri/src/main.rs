fn main() {
    if let Err(error) = debin_lib::run() {
        eprintln!("Gagal menjalankan Debin: {error}");
        std::process::exit(1);
    }
}
