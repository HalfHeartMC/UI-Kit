use style::values::specified::{Display, box_::DisplayInside};

pub(crate) fn is_flex_or_grid(display: &Display) -> bool {
    matches!(display.inside(), DisplayInside::Flex | DisplayInside::Grid)
}

pub(crate) fn value(property: &str, computed: String, flex_or_grid_item: bool) -> String {
    let minimum = matches!(
        property,
        "min-width" | "min-height" | "min-inline-size" | "min-block-size"
    );
    if minimum && computed == "auto" && !flex_or_grid_item {
        return "0px".to_owned();
    }
    computed
}

pub(crate) fn longhand_for(property: &str) -> &str {
    match property {
        "-webkit-line-clamp" => "line-clamp",
        other => other,
    }
}
