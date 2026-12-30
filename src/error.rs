use std::{ error, fmt };

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Parse(usvg::Error),
    InvalidSize,
    InvalidSvg(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(err) => write!(f, "failed to parse SVG: {err}"),
            Self::InvalidSize => write!(f, "SVG has an invalid viewport size"),
            Self::InvalidSvg(message) => { write!(f, "Invalid SVG: {message}") }
        }
    }
}

impl error::Error for Error {}

impl From<usvg::Error> for Error {
    fn from(value: usvg::Error) -> Self {
        Self::Parse(value)
    }
}
