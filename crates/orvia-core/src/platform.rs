use std::{io, path::PathBuf};

pub trait Platform {
    fn data_dir(&self) -> io::Result<PathBuf>;
    fn log_dir(&self) -> io::Result<PathBuf>;
}