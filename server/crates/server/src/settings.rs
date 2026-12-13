//! Every setting the server and `siderealctl` read, by name.
//!
//! Names follow `SIDEREAL_<SECTION>_<NAME>` (ADR-021). Code reads a setting
//! only through these constants, so the readers and the error text cannot
//! drift apart.

/// The port the HTTP listener binds; default 5000.
pub const HTTP_PORT: &str = "SIDEREAL_HTTP_PORT";
/// The folder of built web shell files; unset serves none.
pub const HTTP_WEB_ROOT: &str = "SIDEREAL_HTTP_WEB_ROOT";
/// Origins allowed beyond the request's own.
pub const HTTP_ALLOWED_ORIGINS: &str = "SIDEREAL_HTTP_ALLOWED_ORIGINS";
/// Peers whose forwarded headers the server believes.
pub const HTTP_TRUSTED_PROXIES: &str = "SIDEREAL_HTTP_TRUSTED_PROXIES";
