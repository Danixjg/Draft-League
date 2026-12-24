//! The app in a browser tab (specs/12-web.md): the desktop app's screens and logic,
//! compiled to WebAssembly. The page asks with the same command names and arguments as
//! the desktop interface and gets the same views back. Everything stays in the tab.

#[cfg(target_arch = "wasm32")]
mod exports;
mod page;
mod site;

pub use page::Page;
pub use site::SiteData;
