#[cfg(unix)]
include!("watch_impl.rs.inc");

#[cfg(not(unix))]
fn main() {}
