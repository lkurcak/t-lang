// A `ReadDir` is intrinsic: only `Fs::read_dir` makes one, of a directory
// it read (lemma F1 of docs/48-files.md, as docs/136-directories.md keeps
// it).
fn main() {
    let d = std::fs::ReadDir {}; // error: `ReadDir` is intrinsic: only its own functions make one or take one apart
    d.discard();
}
