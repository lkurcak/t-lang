// Reading a directory keeps what it read in memory: it's `with alloc`.
use std::fs::Fs;

fn read(fs: &Fs) -> bool with {} {
    fs.read_dir(".").is_ok() // error: alloc
}

fn main(os: std::Os) with alloc {
    let _ = read(&os.fs);
}
