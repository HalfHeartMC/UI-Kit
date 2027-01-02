use style::values::specified::{Display, box_::DisplayInside};

use crate::Computed;

pub(crate) fn is_flex_or_grid(display: &Display) -> bool {
    matches!(display.inside(), DisplayInside::Flex | DisplayInside::Grid)
}

pub(crate) fn value(computed: &Computed, property: &str, value: String) -> String {
    match property {
        "min-width" | "min-height" | "min-inline-size" | "min-block-size" if value == "auto" => {
            let hidden = computed.raw("display").is_some_and(|d| d == "none");
            let ratio = computed.raw("aspect-ratio").is_some_and(|r| r != "auto");
            if hidden || !(computed.flex_or_grid_item || ratio) {
                "0px".to_owned()
            } else {
                value
            }
        }
        "background-size" => {
            let images = computed.raw("background-image");
            repeat_to(value, images.map_or(1, |list| top_level_items(&list).len()))
        }
        _ => value,
    }
}

fn top_level_items(list: &str) -> Vec<&str> {
    let mut depth = 0;
    let mut quoted = false;
    let mut start = 0;
    let mut items = Vec::new();
    for (index, character) in list.char_indices() {
        match character {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                items.push(list[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    items.push(list[start..].trim());
    items
}

fn repeat_to(value: String, count: usize) -> String {
    let items = top_level_items(&value);
    if items.len() >= count {
        return value;
    }
    let repeated: Vec<&str> = items.iter().copied().cycle().take(count).collect();
    repeated.join(", ")
}

pub(crate) fn longhand_for(property: &str) -> &str {
    match property {
        "-webkit-line-clamp" => "line-clamp",
        other => other,
    }
}
