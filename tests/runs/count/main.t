//! A program `tests/cli.rs` runs as its transcript, `main.run`, says: it
//! counts its input's lines, or words, or a file's lines, or says its name,
//! or prompts, or panics in a module, as its first argument says.

mod parts;

use alloc::string::String;
use core::fmt::{Display, Write};
use std::io::Error;

#[derive(Discard)]
enum Failed { Io(Error), Unknown(&'static str), Nothing }

impl Display for Failed {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        match self {
            Failed::Io(e) => e.fmt(w),
            Failed::Unknown(what) => w.write_str(what),
            Failed::Nothing => w.write_str("say what to count: lines or words"),
        }
    }
}

fn main(os: std::Os) -> Result<(), Failed> {
    let mut out = os.stdout;
    let mut text = String::new();
    let mut input = os.stdin;
    let _ = input.read_to_string(&mut text).map_err(Failed::Io)?;
    let n = match os.args.get(0) {
        None => return Err(Failed::Nothing),
        Some("lines") => text.as_str().lines().count(),
        Some("words") => text.as_str().split_whitespace().count(),
        Some("file") => {
            let held = os.fs.read_to_string("held.txt").map_err(Failed::Io)?;
            held.as_str().lines().count()
        },
        Some("name") => {
            out.line(&os.args.program()).map_err(Failed::Io)?;
            return Ok(());
        },
        Some("prompt") => {
            out.put(&"> ").map_err(Failed::Io)?;
            return Ok(());
        },
        Some("panic") => parts::second(os.args.len()),
        Some(other) => {
            let mut err = os.stderr;
            err.line(&"counting nothing").map_err(Failed::Io)?;
            return Err(Failed::Unknown(other));
        },
    };
    out.line(&n).map_err(Failed::Io)?;
    Ok(())
}
