// jalankan di desktop (pengembangan/ujian): cargo run
fn main() {
    // data desktop: ./data-apk (terpisah dari data server)
    let dir = std::path::PathBuf::from("data-apk");
    std::fs::create_dir_all(&dir).ok();
    neyhra::store::set_data_dir(dir);
    neyhra::app_main();
}
