// `export` before a name is the keyword, so a variant can't be.
enum E {
    export A,
}

fn main() {}
// error: this can't be `export`: an enum's variants are public wherever it is
