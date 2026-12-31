//! Windows-only build tool. Use the system LZMS codec at build time and
//! during extraction. No compressor is linked into the input method.
#[cfg(windows)]
mod files;
#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::{
        fs,
        io::{self, Write},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::Storage::Compression::*;
    let mut out = fs::File::create("artifacts/pack/payload.bin")?;
    out.write_all(b"RTPK1")?;
    for &name in files::FILES {
        let input = fs::read(std::path::Path::new("dist").join(name))?;
        let mut buf = vec![0u8; input.len() + 1024 * 1024];
        let mut n = 0;
        unsafe {
            let mut h = null_mut();
            if CreateCompressor(COMPRESS_ALGORITHM_LZMS, null(), &mut h) == 0 {
                return Err(io::Error::last_os_error());
            }
            let block = 16u32 << 20;
            let ok = SetCompressorInformation(
                h,
                COMPRESS_INFORMATION_CLASS_BLOCK_SIZE,
                (&block as *const u32).cast(),
                4,
            ) != 0
                && Compress(
                    h,
                    input.as_ptr().cast(),
                    input.len(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    &mut n,
                ) != 0;
            CloseCompressor(h);
            if !ok {
                return Err(io::Error::other(name));
            }
        }
        out.write_all(name.as_bytes())?;
        out.write_all(&(input.len() as u32).to_le_bytes())?;
        out.write_all(&(n as u32).to_le_bytes())?;
        out.write_all(&crc32fast::hash(&input).to_le_bytes())?;
        out.write_all(&buf[..n])?;
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
