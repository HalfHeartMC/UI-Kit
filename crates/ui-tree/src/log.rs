use ui_arena::Id;
use ui_atoms::Atom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    ChildAdded { parent: Id, child: Id },
    ChildRemoved { parent: Id, child: Id },
    AttributeChanged { node: Id, name: Atom },
    ClassChanged { node: Id },
    TextChanged { node: Id },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reader(usize);

#[derive(Default)]
pub struct MutationLog {
    changes: Vec<Change>,
    start: u64,
    cursors: Vec<u64>,
}

impl MutationLog {
    fn end(&self) -> u64 {
        self.start + self.changes.len() as u64
    }

    pub fn register(&mut self) -> Reader {
        self.cursors.push(self.end());
        Reader(self.cursors.len() - 1)
    }

    pub(crate) fn push(&mut self, change: Change) {
        if !self.cursors.is_empty() {
            self.changes.push(change);
        }
    }

    pub fn drain(&mut self, reader: Reader) -> Vec<Change> {
        let end = self.end();
        let from = std::mem::replace(&mut self.cursors[reader.0], end);
        let pending = self.changes[(from - self.start) as usize..].to_vec();
        let oldest = self.cursors.iter().copied().min().unwrap_or(end);
        self.changes.drain(..(oldest - self.start) as usize);
        self.start = oldest;
        pending
    }

    pub fn retained(&self) -> usize {
        self.changes.len()
    }
}
