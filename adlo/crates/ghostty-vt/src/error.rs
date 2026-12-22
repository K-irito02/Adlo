use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Error {
    #[error("libghostty-vt returned error code {0}")]
    Result(i32),
    #[error("invalid argument: {0}")]
    InvalidArgument(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn check(code: i32) -> Result<()> {
    if code == crate::bindings::Result::SUCCESS { Ok(()) } else { Err(Error::Result(code)) }
}
