//! Il disco vero per il file di configurazione (REQ-163 - REQ-167).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use ctop_core::config::ConfigFs;

/// Accesso al file di configurazione sul disco.
pub struct RealConfigFs;

impl ConfigFs for RealConfigFs {
    fn read_to_string(&self, path: &str) -> io::Result<String> {
        fs::read_to_string(path)
    }

    fn dir_exists(&self, dir: &str) -> bool {
        Path::new(dir).exists()
    }

    fn create_dir_all(&self, dir: &str) -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().recursive(true).mode(0o755).create(dir)
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(dir)
        }
    }

    fn remove_file(&self, path: &str) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn create_private(&self, path: &str) -> io::Result<Box<dyn Write>> {
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        Ok(Box::new(opts.open(path)?))
    }
}
