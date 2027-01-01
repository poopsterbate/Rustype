//! Build native packages using the platform SDK and package manager. All arguments
//! are passed directly to child processes, including paths with spaces.
use rustype_tools::version;
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
macro_rules! cmd {
    ($program:expr $(, $arg:expr)* $(,)?)=>{{
        let mut cmd=Command::new($program);
        $(cmd.arg($arg);)*
        cmd
    }}
}
fn execute(mut cmd: Command) -> io::Result<()> {
    let status = cmd.status()?;
    if !status.success() {
        return Err(io::Error::other(format!("{cmd:?} returned {status}")));
    }
    Ok(())
}
fn capture(mut cmd: Command) -> io::Result<String> {
    let output = cmd.stderr(Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "{cmd:?} returned {}",
            output.status
        )));
    }
    Ok(String::from_utf8(output.stdout)
        .map_err(io::Error::other)?
        .trim_end()
        .into())
}
macro_rules! run{($($arg:expr),+$(,)?)=>{execute(cmd!($($arg),+))?}}
macro_rules! output{($($arg:expr),+$(,)?)=>{capture(cmd!($($arg),+))?}}
#[path = "../mac/bundles.rs"]
mod bundles;
#[path = "../linux/package.rs"]
mod linux;
#[path = "../mac/package.rs"]
mod mac;
struct Work(PathBuf);
impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn main() -> io::Result<()> {
    let platform = env::args().nth(1).expect("Specify mac or linux");
    assert!(matches!(platform.as_str(), "linux" | "mac"));
    fs::create_dir_all("dist")?;
    fs::create_dir_all("artifacts")?;
    let base = env::current_dir()?.join("artifacts");
    let path = PathBuf::from(output!("mktemp", "-d", base.join("package.XXXXXXXX")));
    assert!(path.parent() == Some(base.as_path()) && path.is_dir());
    let work = Work(path);
    let product = if platform == "mac" {
        mac::package(&work.0)?
    } else {
        linux::package(&work.0)?
    };
    println!("{:x}  {product}", Sha256::digest(fs::read(product)?));
    Ok(())
}
