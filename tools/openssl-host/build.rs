fn main() {
    let libs = openssl_src::Build::new().build();
    std::fs::write("prefix", libs.include_dir().parent().unwrap().as_os_str().as_encoded_bytes()).unwrap();
}
