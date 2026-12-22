//! Stands in for the real crate, so the app doesn't need the libxdo system library.
//! `muda` only uses it for Cut, Copy, Paste and Select All menu items, which the app doesn't have.

pub struct XDo;

impl XDo {
    pub fn new(_display: Option<&str>) -> Result<Self, ()> {
        Err(())
    }

    pub fn send_keysequence(&self, _keys: &str, _delay: u32) -> Result<(), ()> {
        Err(())
    }
}
