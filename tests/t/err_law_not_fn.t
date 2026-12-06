// No name can start a trait's member, so `law` there is the keyword.
trait Count {
    fn count(&self) -> u8;
    law type Item;
}

fn main() {}
// error: expected `fn` after `law`, found `type`
