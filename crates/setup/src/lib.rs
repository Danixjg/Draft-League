//! From a clean clone to the running app (`cargo setup`). Each step looks first and
//! skips what is already done, so running it again is quick and is also how to start
//! the app the next time.

pub mod args;
pub mod data;
pub mod models;
pub mod tools;

#[cfg(test)]
mod test_support;
