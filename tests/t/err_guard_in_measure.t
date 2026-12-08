// A measure's `match` says which variant a value is: an arm's guard would
// say more.
enum Shape { Dot, Line(u8) }

impl Shape {
    #[measure]
    fn long(&self) -> bool {
        match self {
            Shape::Line(_) if true => true,
            _ => false,
        }
    }
}

fn main() {}
// error: a measure's `match` can only say which variant a value is: its arms can't have guards
