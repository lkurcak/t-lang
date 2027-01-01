//! `extern fn` and volatile accesses (docs/40-extern.md), which only a
//! machine can run: each program of `tests/extern` is built, run, and must
//! write what its `// prints:` lines say to `stdout`, and end with the
//! code its `// exit:` says, or 0.
//!
//! A `hosted_*` program is built for the hosted target, and calls the C
//! library, and the C file beside it, if it has one, compiled with it. One
//! that's a package, a directory, links the C libraries its packages'
//! `links` say (docs/112-ffi.md), built first, as shared libraries, from
//! the C files of its `c/`: `c/x.c` is `libx`. A `machine_*` one is built
//! for the freestanding target, and linked with `shared/machine.c`, a
//! machine whose device it drives, and its own `.c` beside it, if it has
//! one: its object must need nothing but the platform's functions, the C
//! functions it imports, and none of the platform's it writes itself.
//!
//! The rules of `extern fn` are tested with the other programs, in
//! `tests/t` (`*extern*`, `*volatile*`), and `tests/freestanding`.
//!
//! Here too is what a program does as it runs out of a machine's stack
//! (C5 of docs/33-c-backend.md), which the interpreter's isn't:
//! `extern/stack/runs_out.t`. And how its threads wait (docs/141-waiting.md),
//! asleep, on each of the two things they sleep on: `extern/waiting/waits.t`.

#[path = "shared/platform.rs"]
mod platform;

use std::fs;
use std::path::{Path, PathBuf};
use t_lang::Target;

/// The first file of each case: `tests/extern/*.t`, and the `main.t` of
/// each directory.
fn cases() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/extern");
    let mut out: Vec<PathBuf> = (fs::read_dir(dir).unwrap())
        .map(|e| e.unwrap().path())
        .filter_map(|p| match p.is_dir() {
            true => Some(p.join("main.t")).filter(|m| m.exists()),
            false => p.extension().is_some_and(|e| e == "t").then_some(p),
        })
        .collect();
    out.sort();
    out
}

/// Builds each C file of `src`, `x.c`, into a shared library, `libx`, in
/// `dir`, and gives back what the C compiler needs to link a program with
/// them and run it from anywhere: where they are.
fn shared_libraries(src: &Path, dir: &Path) -> Result<Vec<String>, String> {
    fs::create_dir_all(dir).unwrap();
    let cc = t_lang::cgen::c_compiler();
    let ext = if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    for c in fs::read_dir(src).map_err(|e| e.to_string())? {
        let c = c.unwrap().path();
        let Some(stem) = c
            .file_stem()
            .filter(|_| c.extension().is_some_and(|e| e == "c"))
        else {
            continue;
        };
        let out = dir.join(format!("lib{}.{ext}", stem.to_string_lossy()));
        let mut command = std::process::Command::new(&cc);
        command
            .args(["-std=c11", "-O2", "-shared", "-fPIC", "-o"])
            .arg(&out)
            .arg(&c);
        if cfg!(target_os = "macos") {
            command.arg(format!("-Wl,-install_name,{}", out.display()));
        }
        let built = command
            .output()
            .map_err(|e| format!("cannot run `{cc}`: {e}"))?;
        if !built.status.success() {
            return Err(format!(
                "`{}` didn't build:\n{}",
                c.display(),
                String::from_utf8_lossy(&built.stderr)
            ));
        }
    }
    let at = dir.display();
    Ok(vec![format!("-L{at}"), format!("-Wl,-rpath,{at}")])
}

/// The text after `marker` on each line of `src` that has it.
fn directives<'a>(src: &'a str, marker: &str) -> Vec<&'a str> {
    (src.lines())
        .filter_map(|l| Some(l[l.find(marker)? + marker.len()..].trim()))
        .collect()
}

/// The names of the C functions `src` imports: `extern fn f(..);`, or
/// `pub extern fn f(..);` in a module.
fn imports(src: &str) -> Vec<String> {
    (src.lines())
        .map(|l| l.trim().trim_start_matches("pub "))
        .filter(|l| l.starts_with("extern fn ") && l.ends_with(';'))
        .filter_map(|l| Some(l["extern fn ".len()..l.find('(')?].to_string()))
        .collect()
}

#[test]
#[cfg_attr(windows, ignore = "the C backend is for Linux and macOS, for now")]
fn what_needs_the_machine_runs_on_one() {
    let dir = std::env::temp_dir().join(format!("t-lang-extern-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    let mut n = 0;
    for p in cases() {
        let package = p.file_name().is_some_and(|n| n == "main.t");
        let named = if package { p.parent().unwrap() } else { &p };
        let name = named.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(&p).unwrap();
        let target = match name.starts_with("machine_") {
            true => Target::Freestanding,
            false => Target::Hosted,
        };
        n += 1;
        let options = t_lang::cgen::Options {
            lines: false,
            target,
            release: false,
        };
        let built = t_lang::build_c(&p, &src, &t_lang::load::read_file, options);
        let c = match built.result {
            Ok(c) => c,
            Err(e) => {
                failures.push(format!("{name} didn't build: {}", e.message));
                continue;
            }
        };
        let mut args = Vec::new();
        let beside = p.with_extension("c");
        if !package && beside.exists() {
            args.push(beside.display().to_string());
        }
        let sources = named.join("c");
        if package && sources.is_dir() {
            match shared_libraries(&sources, &dir.join(format!("{name}-lib"))) {
                Ok(more) => args.extend(more),
                Err(e) => {
                    failures.push(format!("{name}: {e}"));
                    continue;
                }
            }
        }
        // Each access of a `Volatile` is C's `volatile` (lemma V): its
        // reads and its writes.
        let read = |line: &str| line.contains("return *(volatile ");
        let write =
            |line: &str| line.trim_start().starts_with("*(volatile ") && line.contains(" = ");
        let uses = |m: &str| src.contains(&format!(".{m}("));
        if src.contains("Volatile::")
            && ((uses("read") && !c.lines().any(read)) || (uses("write") && !c.lines().any(write)))
        {
            failures.push(format!(
                "{name}: its C reads or writes a `Volatile` but not volatilely"
            ));
        }
        let exe = dir.join(&name);
        let built = match target {
            Target::Hosted => t_lang::cgen::compile_linked(&c, &exe, target, &built.links, &args)
                .map_err(String::from),
            Target::Freestanding => {
                let more: Vec<PathBuf> = Some(p.with_extension("c"))
                    .filter(|c| c.exists())
                    .into_iter()
                    .collect();
                platform::link_with(&c, &exe, "machine.c", &more, &imports(&src))
            }
        };
        if let Err(e) = built {
            failures.push(format!("{name}: {e}"));
            continue;
        }
        let out = std::process::Command::new(&exe).output().unwrap();
        let want: String = directives(&src, "// prints:")
            .iter()
            .map(|l| format!("{l}\n"))
            .collect();
        let got = String::from_utf8_lossy(&out.stdout);
        if !got.starts_with(&want) {
            failures.push(format!("{name}: printed {got:?}, not {want:?}"));
        }
        let code: i32 = directives(&src, "// exit:")
            .first()
            .map_or(0, |c| c.parse().unwrap());
        if out.status.code() != Some(code) {
            failures.push(format!(
                "{name}: ended with {}, not {code}; it wrote {:?}",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    let _ = fs::remove_dir_all(&dir);
    assert!(n >= 3, "only {n} cases");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The program at `file`, compiled with the C compiler's flags `more` too,
/// as `exe`.
#[cfg(unix)]
fn build(file: &str, exe: &Path, more: &[&str]) {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let src = fs::read_to_string(&p).unwrap();
    let options = t_lang::cgen::Options {
        lines: true,
        target: Target::Hosted,
        release: true,
    };
    let built = t_lang::build_c(&p, &src, &t_lang::load::read_file, options);
    let c = built.result.unwrap_or_else(|e| panic!("{}", e.message));
    let more: Vec<String> = more.iter().map(|f| f.to_string()).collect();
    if let Err(e) = t_lang::cgen::compile_linked(&c, exe, Target::Hosted, &[], &more) {
        panic!("{}", String::from(e));
    }
}

/// A program that runs out of stack says so and ends with 1, whichever
/// thread it is and however big its frames, with all it wrote before (C5
/// of docs/33-c-backend.md). Of the two things that see to it, each is
/// tried where the other can't: touching each page of a frame, of frames
/// bigger than the guard; and the guard, of frames smaller than it that a
/// C compiler told not to touch them makes. Without either, a thread's
/// stack went on in the next one's.
#[cfg(unix)]
#[test]
fn a_stack_that_runs_out_says_so() {
    let dir = std::env::temp_dir().join(format!("t-lang-stack-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (exe, untouched) = (dir.join("runs-out"), dir.join("untouched"));
    let file = "tests/extern/stack/runs_out.t";
    build(file, &exe, &[]);
    build(file, &untouched, &["-fno-stack-clash-protection"]);
    let said = |exe: &Path, args: &[&str]| {
        let out = std::process::Command::new(exe).args(args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(err, "runtime error: stack overflow\n", "{args:?}");
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    for way in [
        "small",
        "wide",
        "small-thread",
        "wide-thread",
        "together",
        "dropped",
    ] {
        assert_eq!(said(&exe, &[way]), "before\n", "{way}");
    }
    // Where the arrays end, moved by less than a page at a time, over more
    // than the 64 KiB of one.
    for shift in 0..32 {
        let shift = (shift * 80).to_string();
        let wrote = said(&untouched, &["shifted-thread", &shift]);
        assert_eq!(wrote, "before\n", "{shift}");
    }
    // Every line it wrote, whole, though it was writing one.
    let wrote = said(&exe, &["writes"]);
    let lines: Vec<&str> = wrote.lines().collect();
    assert!(lines.len() > 1000, "only {} lines", lines.len());
    assert_eq!(lines[0], "before");
    for (i, line) in lines[1..].iter().enumerate() {
        assert_eq!(*line, i.to_string());
    }
    // Another thread's panic, which is being said, is said to its end.
    let out = std::process::Command::new(&exe)
        .arg("panicking")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(&"x".repeat(20000)), "{err}");
    assert!(!err.contains("stack overflow"), "{err}");
    assert_eq!(out.status.code(), Some(101));
    // An address that nothing is at, but not the stack's, is no overflow:
    // it's said whose mistake that is.
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(&exe)
        .arg("address")
        .output()
        .unwrap();
    let signal = out.status.signal();
    assert!(
        signal == Some(libc::SIGSEGV) || signal == Some(libc::SIGBUS),
        "{out:?}"
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "runtime error: an address that nothing is at was used: a mistake in `unsafe` code, \
         or in a C library\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Runs `exe` with `arg`: what it wrote, and how much of a processor's time
/// it took. One that hasn't ended in a minute is stopped, and fails.
#[cfg(unix)]
#[allow(clippy::zombie_processes)] // `wait4` waits for it, which says the time
fn timed(exe: &Path, arg: &str) -> (String, std::time::Duration) {
    use std::io::Read;
    use std::time::{Duration, Instant};
    let mut child = std::process::Command::new(exe)
        .arg(arg)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id() as libc::pid_t;
    let deadline = Instant::now() + Duration::from_secs(60);
    let (mut status, mut used) = (0, unsafe { std::mem::zeroed::<libc::rusage>() });
    // SAFETY: `wait4` writes to the two, which are there; the child is this
    // process's, and nothing else waits for it.
    while unsafe { libc::wait4(pid, &mut status, libc::WNOHANG, &mut used) } == 0 {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("`{} {arg}` waits for ever", exe.display());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(status, 0, "`{} {arg}`", exe.display());
    let mut wrote = String::new();
    (child.stdout.take().unwrap())
        .read_to_string(&mut wrote)
        .unwrap();
    let of = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
    (wrote, of(used.ru_utime) + of(used.ru_stime))
}

/// A thread that waits is asleep, in every way there is to wait, and none
/// is left asleep: on what this system has to sleep on, and on what any has
/// (`T_NO_FUTEX` in `src/cgen/hosted.h`), which is macOS's.
#[cfg(unix)]
#[test]
fn threads_that_wait_sleep_and_are_woken() {
    let dir = std::env::temp_dir().join(format!("t-lang-waits-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (name, more) in [("own", &[][..]), ("any", &["-DT_NO_FUTEX"][..])] {
        let exe = dir.join(name);
        build("tests/extern/waiting/waits.t", &exe, more);
        // Twelve threads wait half a second each. Spinning, on two
        // processors, they'd take one second of them.
        let (wrote, used) = timed(&exe, "long");
        assert_eq!(wrote, "4\n", "{name}");
        assert!(used.as_millis() < 250, "{name}: waiting took {used:?}");
        for _ in 0..20 {
            let (wrote, _) = timed(&exe, "often");
            assert_eq!(wrote, "24000\n300 0\n1503000\n20000\n100\n", "{name}");
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

/// Whether `clang`, which compiles the GPU's code, can: whether it has the
/// NVPTX target, which Linux's and LLVM's own builds have, and Apple's
/// hasn't.
fn clang_has_nvptx() -> bool {
    std::process::Command::new("clang")
        .arg("-print-targets")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("nvptx64"))
}

/// What's wrong with PTX `text`'s floats, if anything: each operation that
/// rounds rounds to nearest, `.rn`, on its own, and none is approximate or
/// flushes subnormals to zero (lemma K4 of docs/114-kernels.md). An `fma` is
/// a `mul_add`'s.
fn rounding(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        let op = match line.split_whitespace().next() {
            Some(p) if p.starts_with('@') => line.split_whitespace().nth(1),
            op => op,
        };
        let Some(op) = op.filter(|op| op.ends_with(".f32") || op.ends_with(".f64")) else {
            continue;
        };
        let parts: Vec<&str> = op.split('.').collect();
        if parts.contains(&"ftz") || parts.contains(&"approx") || parts.contains(&"full") {
            return Some(format!("`{line}` isn't IEEE 754's"));
        }
        let rounds = ["add", "sub", "mul", "div", "sqrt", "fma"];
        let never = ["mad", "rcp", "rsqrt", "ex2", "lg2", "sin", "cos", "tanh"];
        if never.contains(&parts[0]) || (rounds.contains(&parts[0]) && !parts.contains(&"rn")) {
            return Some(format!("`{line}` may round otherwise than T says"));
        }
    }
    None
}

/// Each program of `tests/gpu` is built, with its kernels' PTX, which it
/// prints, each module after a line `== name`: each must have the kernels
/// its `// module name:` line says, by name, and round as T does, with no
/// `fma` if its `// fma:` says `none`. One whose `// build error:` says one
/// mustn't build.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "only Linux's clang has the NVPTX target for sure"
)]
fn kernels_compile_to_ptx() {
    assert!(
        clang_has_nvptx(),
        "this machine's `clang` has no NVPTX target"
    );
    let dir = std::env::temp_dir().join(format!("t-lang-gpu-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let gpu = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gpu");
    let mut cases: Vec<PathBuf> = (fs::read_dir(&gpu).unwrap())
        .map(|e| e.unwrap().path())
        .filter_map(|p| match p.is_dir() {
            true => Some(p.join("main.t")),
            false => p.extension().is_some_and(|e| e == "t").then_some(p),
        })
        .collect();
    cases.sort();
    let mut failures = Vec::new();
    for p in &cases {
        let src = fs::read_to_string(p).unwrap();
        let name = p.strip_prefix(&gpu).unwrap().display().to_string();
        let options = t_lang::cgen::Options {
            lines: false,
            target: Target::Hosted,
            release: false,
        };
        let built = t_lang::build_c(p, &src, &t_lang::load::read_file, options);
        if let Some(want) = directives(&src, "// build error:").first() {
            match built.result {
                Err(e) if e.message.contains(want) => {}
                Err(e) => failures.push(format!("{name}: said {:?}, not {want:?}", e.message)),
                Ok(_) => failures.push(format!("{name}: built")),
            }
            continue;
        }
        let c = match built.result {
            Ok(c) => c,
            Err(e) => {
                failures.push(format!("{name} didn't build: {}", e.message));
                continue;
            }
        };
        let exe = dir.join(name.replace('/', "_"));
        if let Err(e) = t_lang::cgen::compile(&c, &exe, Target::Hosted) {
            failures.push(format!("{name}: {e}"));
            continue;
        }
        let out = std::process::Command::new(&exe).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        // What the program printed of `Ptx::params`, before its modules.
        let head = text.split("== ").next().unwrap_or("");
        let got: Vec<&str> = (head.lines())
            .filter_map(|l| l.strip_prefix("params "))
            .collect();
        let want = directives(&src, "// params ");
        if got != want {
            failures.push(format!("{name}: params {got:?}, not {want:?}"));
        }
        let modules: Vec<(&str, &str)> = (text.split("== ").skip(1))
            .map(|m| m.split_once('\n').unwrap_or((m, "")))
            .collect();
        let want = directives(&src, "// module ");
        if modules.len() != want.len() {
            failures.push(format!(
                "{name}: printed {} modules, not {}",
                modules.len(),
                want.len()
            ));
        }
        for (w, (module, ptx)) in want.iter().zip(&modules) {
            let (label, entries) = w.split_once(':').unwrap();
            let mut want: Vec<&str> = entries.split(',').map(str::trim).collect();
            want.sort();
            let mut got: Vec<&str> = (ptx.lines())
                .filter_map(|l| l.trim().strip_prefix(".visible .entry "))
                .map(|l| l.trim_end_matches('('))
                .collect();
            got.sort();
            if *module != label || got != want {
                failures.push(format!(
                    "{name}: module {module} has {got:?}, not {label}'s {want:?}"
                ));
            }
            if let Some(why) = rounding(ptx) {
                failures.push(format!("{name}: {why}"));
            }
            if directives(&src, "// fma:").first() == Some(&"none") && ptx.contains("fma.") {
                failures.push(format!("{name}: module {module} has an `fma`"));
            }
        }
    }
    let _ = fs::remove_dir_all(&dir);
    assert!(cases.len() >= 3, "only {} cases", cases.len());
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
