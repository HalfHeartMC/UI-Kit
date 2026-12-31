use std::collections::BTreeMap;
use ui_units::{Au, Rect};

pub type Boxes = BTreeMap<String, Vec<Rect>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    Missing {
        element: String,
    },
    Unexpected {
        element: String,
    },
    FragmentCount {
        element: String,
        expected: usize,
        actual: usize,
    },
    Edge {
        element: String,
        fragment: usize,
        edge: Edge,
        by: Au,
    },
}

fn edges(rect: &Rect) -> [(Edge, Au); 4] {
    [
        (Edge::Left, rect.origin.x),
        (Edge::Top, rect.origin.y),
        (Edge::Right, rect.right()),
        (Edge::Bottom, rect.bottom()),
    ]
}

pub fn compare(expected: &Boxes, actual: &Boxes) -> Vec<Difference> {
    let mut found = Vec::new();
    for (element, want) in expected {
        let element = element.clone();
        let Some(got) = actual.get(&element) else {
            found.push(Difference::Missing { element });
            continue;
        };
        if want.len() != got.len() {
            found.push(Difference::FragmentCount {
                element,
                expected: want.len(),
                actual: got.len(),
            });
            continue;
        }
        for (fragment, (want, got)) in want.iter().zip(got).enumerate() {
            for ((edge, a), (_, b)) in edges(want).into_iter().zip(edges(got)) {
                if a != b {
                    found.push(Difference::Edge {
                        element: element.clone(),
                        fragment,
                        edge,
                        by: b - a,
                    });
                }
            }
        }
    }
    found.extend(
        actual
            .keys()
            .filter(|element| !expected.contains_key(*element))
            .map(|element| Difference::Unexpected {
                element: element.clone(),
            }),
    );
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(entries: &[(&str, &[i32])]) -> Boxes {
        entries
            .iter()
            .map(|(name, widths)| {
                let rects = widths
                    .iter()
                    .map(|&width| Rect::new(Au::ZERO, Au::ZERO, Au::new(width), Au::new(60)))
                    .collect();
                ((*name).to_owned(), rects)
            })
            .collect()
    }

    #[test]
    fn names_the_element_edge_and_amount() {
        let found = compare(&boxes(&[("a", &[100])]), &boxes(&[("a", &[101])]));
        assert_eq!(
            found,
            [Difference::Edge {
                element: "a".into(),
                fragment: 0,
                edge: Edge::Right,
                by: Au::new(1),
            }]
        );
    }

    #[test]
    fn reports_missing_extra_and_split_elements() {
        let want = boxes(&[("gone", &[1]), ("split", &[1])]);
        let got = boxes(&[("new", &[1]), ("split", &[1, 1])]);
        assert_eq!(compare(&want, &got).len(), 3);
        assert!(compare(&want, &want).is_empty());
    }
}
