//! From a clean clone to the running app (`cargo setup`). Each step looks first and
//! skips what is already done, so running it again is quick and is also how to start
//! the app the next time.

pub mod args;
pub mod container;
pub mod data;
pub mod models;
pub mod tools;
pub mod website;

#[cfg(test)]
mod test_support;
