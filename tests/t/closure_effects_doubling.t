// What each of these does is what the two before it do, so there are 2^27
// ways from the last to the first. Each is gone through once
// (`Projections::revealed`).
fn f0() -> impl Fn(u64) -> u64 + Discard { |n: u64| if n == 7 { panic("seven") } else { n } }

fn f1() -> impl Fn(u64) -> u64 + Discard { |n: u64| n / 2 }

fn f2() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f1()(n / 2) / 2 + f0()(n / 4) / 2 }
}

fn f3() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f2()(n / 2) / 2 + f1()(n / 4) / 2 }
}

fn f4() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f3()(n / 2) / 2 + f2()(n / 4) / 2 }
}

fn f5() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f4()(n / 2) / 2 + f3()(n / 4) / 2 }
}

fn f6() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f5()(n / 2) / 2 + f4()(n / 4) / 2 }
}

fn f7() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f6()(n / 2) / 2 + f5()(n / 4) / 2 }
}

fn f8() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f7()(n / 2) / 2 + f6()(n / 4) / 2 }
}

fn f9() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f8()(n / 2) / 2 + f7()(n / 4) / 2 }
}

fn f10() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f9()(n / 2) / 2 + f8()(n / 4) / 2 }
}

fn f11() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f10()(n / 2) / 2 + f9()(n / 4) / 2 }
}

fn f12() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f11()(n / 2) / 2 + f10()(n / 4) / 2 }
}

fn f13() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f12()(n / 2) / 2 + f11()(n / 4) / 2 }
}

fn f14() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f13()(n / 2) / 2 + f12()(n / 4) / 2 }
}

fn f15() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f14()(n / 2) / 2 + f13()(n / 4) / 2 }
}

fn f16() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f15()(n / 2) / 2 + f14()(n / 4) / 2 }
}

fn f17() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f16()(n / 2) / 2 + f15()(n / 4) / 2 }
}

fn f18() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f17()(n / 2) / 2 + f16()(n / 4) / 2 }
}

fn f19() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f18()(n / 2) / 2 + f17()(n / 4) / 2 }
}

fn f20() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f19()(n / 2) / 2 + f18()(n / 4) / 2 }
}

fn f21() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f20()(n / 2) / 2 + f19()(n / 4) / 2 }
}

fn f22() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f21()(n / 2) / 2 + f20()(n / 4) / 2 }
}

fn f23() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f22()(n / 2) / 2 + f21()(n / 4) / 2 }
}

fn f24() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f23()(n / 2) / 2 + f22()(n / 4) / 2 }
}

fn f25() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f24()(n / 2) / 2 + f23()(n / 4) / 2 }
}

fn f26() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f25()(n / 2) / 2 + f24()(n / 4) / 2 }
}

fn f27() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f26()(n / 2) / 2 + f25()(n / 4) / 2 }
}

fn f28() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f27()(n / 2) / 2 + f26()(n / 4) / 2 }
}

fn f29() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f28()(n / 2) / 2 + f27()(n / 4) / 2 }
}

fn f30() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f29()(n / 2) / 2 + f28()(n / 4) / 2 }
}

fn f31() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f30()(n / 2) / 2 + f29()(n / 4) / 2 }
}

fn f32() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f31()(n / 2) / 2 + f30()(n / 4) / 2 }
}

fn f33() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f32()(n / 2) / 2 + f31()(n / 4) / 2 }
}

fn f34() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f33()(n / 2) / 2 + f32()(n / 4) / 2 }
}

fn f35() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f34()(n / 2) / 2 + f33()(n / 4) / 2 }
}

fn f36() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f35()(n / 2) / 2 + f34()(n / 4) / 2 }
}

fn f37() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f36()(n / 2) / 2 + f35()(n / 4) / 2 }
}

fn f38() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f37()(n / 2) / 2 + f36()(n / 4) / 2 }
}

fn f39() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f38()(n / 2) / 2 + f37()(n / 4) / 2 }
}

fn f40() -> impl Fn(u64) -> u64 + Discard {
    |n: u64| if n == 0 { 1 } else { f39()(n / 2) / 2 + f38()(n / 4) / 2 }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let last = f40();
    let twice = move |n: u64| last(last(n));
    out.line(twice(3)) // expect: 1
}
