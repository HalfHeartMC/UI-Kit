use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureHandle(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssetError {
    NotFound(String),
    Failed { name: String, reason: String },
}

impl fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::NotFound(name) => write!(formatter, "asset not found: {name}"),
            AssetError::Failed { name, reason } => {
                write!(formatter, "asset {name} failed to load: {reason}")
            }
        }
    }
}

impl std::error::Error for AssetError {}

pub trait AssetSource {
    fn load(&self, name: &str) -> Result<Vec<u8>, AssetError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Empty;

    impl AssetSource for Empty {
        fn load(&self, name: &str) -> Result<Vec<u8>, AssetError> {
            Err(AssetError::NotFound(name.into()))
        }
    }

    #[test]
    fn missing_assets_are_named() {
        let error = Empty.load("hud.png").unwrap_err();
        assert_eq!(error.to_string(), "asset not found: hud.png");
    }
}
