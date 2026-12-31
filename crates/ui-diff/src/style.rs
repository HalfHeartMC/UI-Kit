use std::collections::BTreeMap;

pub type Styles = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub element: String,
    pub property: String,
    pub expected: Option<String>,
    pub actual: Option<String>,
}

pub fn compare(expected: &Styles, actual: &Styles) -> Vec<Difference> {
    let empty = BTreeMap::new();
    let mut found = Vec::new();
    let added = actual.keys().filter(|key| !expected.contains_key(*key));
    for element in expected.keys().chain(added) {
        let want = expected.get(element).unwrap_or(&empty);
        let got = actual.get(element).unwrap_or(&empty);
        let extra = got.keys().filter(|key| !want.contains_key(*key));
        for property in want.keys().chain(extra) {
            if want.get(property) != got.get(property) {
                found.push(Difference {
                    element: element.clone(),
                    property: property.clone(),
                    expected: want.get(property).cloned(),
                    actual: got.get(property).cloned(),
                });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styles(entries: &[(&str, &str, &str)]) -> Styles {
        let mut all = Styles::new();
        for (element, property, value) in entries {
            all.entry((*element).into())
                .or_default()
                .insert((*property).into(), (*value).into());
        }
        all
    }

    #[test]
    fn reports_changed_missing_and_added_values() {
        let want = styles(&[("a", "color", "red"), ("a", "width", "1px")]);
        let got = styles(&[("a", "color", "blue"), ("b", "width", "1px")]);
        let found = compare(&want, &got);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].expected.as_deref(), Some("red"));
        assert_eq!(found[0].actual.as_deref(), Some("blue"));
        assert!(compare(&want, &want).is_empty());
    }
}
