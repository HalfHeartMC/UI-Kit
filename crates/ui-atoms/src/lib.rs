use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Atom(u32);

#[derive(Default)]
pub struct Atoms {
    ids: HashMap<Arc<str>, Atom>,
    names: Vec<Arc<str>>,
}

impl Atoms {
    pub fn intern(&mut self, name: &str) -> Atom {
        if let Some(&atom) = self.ids.get(name) {
            return atom;
        }
        let atom = Atom(u32::try_from(self.names.len()).expect("atom table is full"));
        let shared: Arc<str> = name.into();
        self.names.push(shared.clone());
        self.ids.insert(shared, atom);
        atom
    }

    pub fn name(&self, atom: Atom) -> Option<&str> {
        self.names.get(atom.0 as usize).map(|name| &**name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_text_gives_equal_atoms() {
        let mut atoms = Atoms::default();
        let first = atoms.intern("div");
        assert_eq!(atoms.intern("div"), first);
        assert_ne!(atoms.intern("DIV"), first);
        assert_eq!(atoms.name(first), Some("div"));
    }
}
