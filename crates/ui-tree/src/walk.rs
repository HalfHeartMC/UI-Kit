use crate::tree::{NodeId, Tree};

pub struct Children<'a> {
    tree: &'a Tree,
    next: Option<NodeId>,
}

impl Iterator for Children<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        let current = self.next?;
        self.next = self.tree.next_sibling(current);
        Some(current)
    }
}

pub struct Ancestors<'a> {
    tree: &'a Tree,
    next: Option<NodeId>,
}

impl Iterator for Ancestors<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        let current = self.next?;
        self.next = self.tree.parent(current);
        Some(current)
    }
}

pub struct Descendants<'a> {
    tree: &'a Tree,
    root: NodeId,
    next: Option<NodeId>,
}

impl Iterator for Descendants<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        let current = self.next?;
        self.next = self.tree.first_child(current).or_else(|| {
            let mut node = current;
            while node != self.root {
                if let Some(sibling) = self.tree.next_sibling(node) {
                    return Some(sibling);
                }
                node = self.tree.parent(node)?;
            }
            None
        });
        Some(current)
    }
}

impl Tree {
    pub fn children(&self, id: NodeId) -> Children<'_> {
        Children {
            tree: self,
            next: self.first_child(id),
        }
    }

    pub fn ancestors(&self, id: NodeId) -> Ancestors<'_> {
        Ancestors {
            tree: self,
            next: self.parent(id),
        }
    }

    pub fn descendants(&self, id: NodeId) -> Descendants<'_> {
        Descendants {
            tree: self,
            root: id,
            next: self.first_child(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Namespace, Tree};

    #[test]
    fn walks_in_document_order_and_stays_inside_the_start_node() {
        let mut tree = Tree::new();
        let ids: Vec<_> = (0..4)
            .map(|_| tree.create_element(Namespace::Html, "i"))
            .collect();
        let root = tree.document();
        tree.append(root, ids[0]);
        tree.append(ids[0], ids[1]);
        tree.append(ids[1], ids[2]);
        tree.append(root, ids[3]);
        assert_eq!(tree.descendants(ids[0]).collect::<Vec<_>>(), ids[1..3]);
        assert_eq!(tree.descendants(root).collect::<Vec<_>>(), ids);
        assert_eq!(tree.ancestors(ids[2]).count(), 3);
    }
}
