use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Usage(String),

    #[error("can't convert {from} to {to}")]
    NoRoute {
        from: String,
        to: String,
        reachable: Vec<String>,
    },

    #[error("{tool} is not installed")]
    MissingBackend { tool: String, hint: String },

    #[error("{tool} failed: {message}")]
    Failed { tool: String, message: String },

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_) => 2,
            Self::NoRoute { .. } => 3,
            Self::MissingBackend { .. } => 4,
            Self::Failed { .. } | Self::Io(_) => 5,
        }
    }

    pub fn details(&self) -> String {
        match self {
            Self::NoRoute {
                from, reachable, ..
            } => route_hint(from, reachable),
            Self::MissingBackend { hint, .. } if !hint.is_empty() => format!("\n\n  {hint}"),
            _ => String::new(),
        }
    }
}

fn route_hint(from: &str, reachable: &[String]) -> String {
    if reachable.is_empty() {
        return format!("\n\n  Nothing reads .{from} files.");
    }
    let list = reachable.join(", ");
    let suggestion =
        crate::core::suggest::preferred(from, reachable).unwrap_or(reachable[0].as_str());
    format!("\n\n  {from} can become: {list}\n\n  forma which {from} {suggestion}")
}
