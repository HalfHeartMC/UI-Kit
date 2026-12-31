pub mod capture;
pub mod case;
pub mod golden;
pub mod import;
pub mod markup;
pub mod server;
pub mod webdriver;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
