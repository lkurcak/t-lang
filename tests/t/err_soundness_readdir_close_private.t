// Freeing what a directory read is private: it's freed by dropping its
// `ReadDir`, once, after which it's gone.
fn main(os: std::Os) with alloc {
    match os.fs.read_dir(".") {
        Ok(d) => d.os_close(), // error: private
        Err(_) => {},
    }
}
