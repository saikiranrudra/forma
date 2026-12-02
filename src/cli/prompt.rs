use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use inquire::{Confirm, InquireError, Select, Text};

use crate::core::error::Error;

pub enum Prompt<T> {
    Answer(T),
    Cancelled,
}

pub fn is_tty() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

pub fn ask_input() -> Result<Prompt<PathBuf>, Error> {
    match Text::new("File to convert").prompt() {
        Ok(value) => {
            let value = value.trim();
            if value.is_empty() {
                return Err(Error::Usage("pass an input file".into()));
            }
            Ok(Prompt::Answer(PathBuf::from(value)))
        }
        Err(err) => map_cancel(err),
    }
}

pub fn ask_format(from: &str, options: Vec<String>) -> Result<Prompt<String>, Error> {
    match Select::new(&format!("Convert {from} to"), options)
        .with_starting_cursor(0)
        .prompt()
    {
        Ok(value) => Ok(Prompt::Answer(value)),
        Err(err) => map_cancel(err),
    }
}

pub fn confirm_overwrite(path: &Path) -> Result<Prompt<bool>, Error> {
    match Confirm::new(&format!("{} already exists. Overwrite?", path.display()))
        .with_default(false)
        .prompt()
    {
        Ok(value) => Ok(Prompt::Answer(value)),
        Err(err) => map_cancel(err),
    }
}

fn map_cancel<T>(err: InquireError) -> Result<Prompt<T>, Error> {
    match err {
        InquireError::OperationCanceled | InquireError::OperationInterrupted => {
            Ok(Prompt::Cancelled)
        }
        other => Err(Error::Usage(other.to_string())),
    }
}
