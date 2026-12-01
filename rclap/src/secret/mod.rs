pub mod default_secret;
pub type StringSecret = Secret<String>;
pub use default_secret::Secret;
