pub mod bash;
pub mod browser;
pub(crate) mod containers;
pub mod email;
pub mod filesystem;
pub mod mcp;

pub use bash::BashConnector;
pub use email::EmailConnector;
pub(crate) use filesystem::sanitize_user_path;
pub use filesystem::FilesystemConnector;
pub use mcp::{
    build_mcp_connectors, load_mcp_servers, save_mcp_servers, McpConnector, McpServerConfig,
};
