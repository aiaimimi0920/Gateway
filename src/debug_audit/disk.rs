//! Independent key under the private root. Never replace a lost key.
use anyhow::{ensure, Result};
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub(super) fn check(path: &Path) -> Result<()> {
    let meta = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    {
        ensure!(!meta.is_symlink());
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(meta.file_attributes() & 0x400 == 0);
        }
    }
    Ok(())
}
pub(super) fn valid_root(path: &Path) -> bool {
    #[cfg(windows)]
    if !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(b'C'|b'c')|std::path::Prefix::VerbatimDisk(b'C'|b'c')))
    {
        return false;
    }
    path.is_absolute()
        && path.file_name().is_some()
        && !path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
}
pub(super) fn directory(path: &Path) -> Result<()> {
    ensure!(valid_root(path));
    for p in path.ancestors() {
        check(p)?;
    }
    let mut options = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        options.mode(0o700);
    }
    options.recursive(true).create(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        use std::os::unix::fs::PermissionsExt;
        let meta = path.metadata()?;
        // SAFETY: geteuid takes no pointers and has no preconditions.
        ensure!(meta.permissions().mode() & 0o077 == 0 && meta.uid() == unsafe { libc::geteuid() });
    }
    Ok(())
}
pub(super) struct Key {
    aes: aead::LessSafeKey,
    mac: ring::hmac::Key,
}
impl Key {
    pub fn open(path: &Path, exists: bool) -> Result<Self> {
        check(path)?;
        if !exists && !path.try_exists()? {
            let mut raw = [0u8; 64];
            SystemRandom::new()
                .fill(&mut raw)
                .map_err(|_| anyhow::anyhow!("entropy"))?;
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            #[cfg(windows)]
            let raw = dpapi(&mut raw, true)?;
            let mut out = options.open(path)?;
            out.write_all(&raw)?;
            out.sync_all()?;
        }
        let mut raw = Vec::new();
        fs::File::open(path)?.take(16385).read_to_end(&mut raw)?;
        #[cfg(windows)]
        let raw = dpapi(&mut raw, false)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = path.metadata()?;
            ensure!(
                meta.mode() & 0o077 == 0
                    && meta.nlink() == 1
                    && meta.uid() == path.parent().unwrap().metadata()?.uid()
            );
        }
        ensure!(raw.len() == 64);
        let key = aead::UnboundKey::new(&aead::AES_256_GCM, &raw[..32])
            .map_err(|_| anyhow::anyhow!("key"))?;
        Ok(Self {
            aes: aead::LessSafeKey::new(key),
            mac: ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &raw[32..]),
        })
    }
    pub fn tag(&self, bytes: &[u8]) -> String {
        format!(
            "hmac1:{}",
            hex::encode(ring::hmac::sign(&self.mac, bytes).as_ref())
        )
    }
    pub fn seal(&self, aad: &str, mut data: Vec<u8>) -> Result<Vec<u8>> {
        let mut nonce = [0u8; 12];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| anyhow::anyhow!("entropy"))?;
        self.aes
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad.as_bytes()),
                &mut data,
            )
            .map_err(|_| anyhow::anyhow!("seal"))?;
        data.extend(nonce);
        Ok(data)
    }
    pub fn decrypt(&self, aad: &str, mut data: Vec<u8>) -> Result<Vec<u8>> {
        ensure!(data.len() >= 28);
        let index = data.len() - 12;
        let (cipher, nonce) = data.split_at_mut(index);
        let nonce =
            aead::Nonce::try_assume_unique_for_key(nonce).map_err(|_| anyhow::anyhow!("nonce"))?;
        let len = self
            .aes
            .open_in_place(nonce, aead::Aad::from(aad.as_bytes()), cipher)
            .map_err(|_| anyhow::anyhow!("authentication"))?
            .len();
        data.truncate(len);
        Ok(data)
    }
}
#[cfg(windows)]
fn dpapi(bytes: &mut [u8], protect: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    ensure!(!bytes.is_empty() && bytes.len() <= 16384);
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: borrowed input lives through the synchronous call. DPAPI allocates
    // the output; copy then wipe and free it. Never use machine-wide protection.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        ensure!(ok != 0 && !output.pbData.is_null());
        let buf = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let copy = buf.to_vec();
        for byte in buf {
            std::ptr::write_volatile(byte, 0);
        }
        LocalFree(output.pbData.cast());
        Ok(copy)
    }
}
#[cfg(windows)]
pub(super) fn free(path: &Path) -> Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: terminated local path, valid output pointer, optional counters omitted.
    ensure!(
        unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                name.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0
    );
    Ok(free)
}
#[cfg(unix)]
pub(super) fn free(path: &Path) -> Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    let mut buf = std::mem::MaybeUninit::uninit();
    // SAFETY: statvfs initializes the output structure on success only.
    ensure!(unsafe { libc::statvfs(name.as_ptr(), buf.as_mut_ptr()) } == 0);
    let stat = unsafe { buf.assume_init() };
    Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}
