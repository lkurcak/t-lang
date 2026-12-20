// What a measure's result says holds of every value it gives, wherever its
// body isn't seen: so it can't name `self`.
struct Pair { a: u8, b: u8 }

impl Pair {
    #[measure]
    fn small(&self) -> { r: u8 | r <= self.a } { if self.a < self.b { self.a } else { self.b } }
}

fn main() {
    let p = Pair { a: 1, b: 2 };
    let _ = p.small();
}
// error: a measure's result can say only what holds of every value it gives, so `small`'s can't name `self`
