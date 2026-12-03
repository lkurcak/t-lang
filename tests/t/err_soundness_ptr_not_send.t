// Whether C's handle may go to another thread is C's to say: an address
// isn't `Send` unless a type wrapping it says so.
use core::ffi::Ptr;

fn send<T: Send + Discard>(_t: T) {}

fn f(p: Ptr<u8>) {
    send(p);
    // error: `send` needs its `T` to implement `Send`, and `Ptr<u8>` doesn't
}

fn main() {}
