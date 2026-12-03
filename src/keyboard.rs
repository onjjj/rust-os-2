use pc_keyboard::{layouts, DecodedKey, HandleControl, Keyboard, ScancodeSet1};
use spin::Mutex;

static KEYBOARD: Mutex<Keyboard<layouts::Us104Key, ScancodeSet1>> =
    Mutex::new(Keyboard::new(
        ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore,
    ));

pub fn handle_scancode(scancode: u8) {
    let decoded = {
        let mut keyboard = KEYBOARD.lock();
        match keyboard.add_byte(scancode) {
            Ok(Some(event)) => keyboard.process_keyevent(event),
            _ => None,
        }
    };
    if let Some(DecodedKey::Unicode(character)) = decoded {
        crate::print!("{}", character);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test_case]
    fn shift_and_release_decode_correctly() {
        let mut keyboard = Keyboard::new(
            ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore,
        );
        // проверка регистра
        let mut output = ['\0'; 2];
        let mut len = 0;
        for byte in [0x2a, 0x1e, 0x9e, 0xaa, 0x1e, 0x9e] {
            if let Some(event) = keyboard.add_byte(byte).unwrap() {
                if let Some(DecodedKey::Unicode(ch)) = keyboard.process_keyevent(event) {
                    output[len] = ch;
                    len += 1;
                }
            }
        }
        assert_eq!(len, 2);
        assert_eq!(output, ['A', 'a']);
    }
}
