use zellij_tile::prelude::BareKey;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputBuffer {
    value: String,
}

impl InputBuffer {
    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn clear(&mut self) {
        self.value.clear();
    }

    pub fn apply_key(&mut self, key: BareKey) -> bool {
        match key {
            BareKey::Char(character) => {
                self.value.push(character);
                true
            }
            BareKey::Backspace => {
                self.value.pop();
                true
            }
            _ => false,
        }
    }
}
