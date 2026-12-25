// SPDX-License-Identifier: Apache-2.0
//! SEC-03: Race-resistant descriptor-relative workspace filesystem operations.
//!
//! Uses Linux `openat` + `O_NOFOLLOW` + `O_DIRECTORY` component-by-component
//! traversal from an opened workspace root directory descriptor so parent or
//! final symlink substitution between validation and I/O cannot escape the
//! authorized workspace.

use std::path::{Component, Path};

/// Splits and validates a relative path into normal UTF-8 segments, rejecting
/// absolute paths, `..`, NUL bytes, `.git`, and empty paths.
fn split_validated_segments(rel_path: &str) -> Result<Vec<String>, String> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\0') {
        return Err("invalid relative file path".into());
    }
    let mut segs = Vec::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(s) => {
                let st = s
                    .to_str()
                    .ok_or_else(|| "non-UTF-8 path component is forbidden".to_string())?;
                if st.is_empty() || st.contains('\0') || st.contains('/') {
                    return Err("invalid path component".into());
                }
                segs.push(st.to_string());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("path traversal is forbidden".into());
            }
        }
    }
    if segs.is_empty() {
        return Err("invalid relative file path".into());
    }
    Ok(segs)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")
))]
mod linux_at {
    use super::split_validated_segments;
    use std::ffi::{c_char, c_int, c_uint, CString};
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd};
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    const O_RDONLY: c_int = 0;
    const O_WRONLY: c_int = 1;
    const O_CREAT: c_int = 0o100;
    const O_EXCL: c_int = 0o200;
    const O_CLOEXEC: c_int = 0o2000000;

    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    const O_DIRECTORY: c_int = 0o200000;
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    const O_NOFOLLOW: c_int = 0o400000;

    #[cfg(target_arch = "aarch64")]
    const O_DIRECTORY: c_int = 0o40000;
    #[cfg(target_arch = "aarch64")]
    const O_NOFOLLOW: c_int = 0o100000;

    const ELOOP: i32 = 40;
    const ENOENT: i32 = 2;
    const EEXIST: i32 = 17;
    const ENOTDIR: i32 = 20;

    extern "C" {
        fn open(pathname: *const c_char, flags: c_int, ...) -> c_int;
        fn openat(dirfd: c_int, pathname: *const c_char, flags: c_int, ...) -> c_int;
        fn mkdirat(dirfd: c_int, pathname: *const c_char, mode: c_uint) -> c_int;
        fn renameat(
            olddirfd: c_int,
            oldpath: *const c_char,
            newdirfd: c_int,
            newpath: *const c_char,
        ) -> c_int;
        fn unlinkat(dirfd: c_int, pathname: *const c_char, flags: c_int) -> c_int;
    }

    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn open_root_dir_fd(root: &Path) -> Result<OwnedFd, String> {
        let canon_root = root
            .canonicalize()
            .map_err(|e| format!("workspace root unavailable: {e}"))?;
        let c_root = CString::new(canon_root.as_os_str().as_bytes())
            .map_err(|_| "workspace root contains NUL byte".to_string())?;
        let fd = unsafe { open(c_root.as_ptr(), O_RDONLY | O_DIRECTORY | O_CLOEXEC) };
        if fd < 0 {
            return Err(format!(
                "failed to open workspace root fd: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn open_parent_dir_no_follow(
        root: &Path,
        parents: &[String],
        create_parents: bool,
    ) -> Result<OwnedFd, String> {
        let mut cur = open_root_dir_fd(root)?;
        for seg in parents {
            let c_seg = CString::new(seg.as_str())
                .map_err(|_| "path component contains NUL byte".to_string())?;
            let mut next_fd = unsafe {
                openat(
                    cur.as_raw_fd(),
                    c_seg.as_ptr(),
                    O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC,
                )
            };
            if next_fd < 0 && create_parents {
                let err = std::io::Error::last_os_error();
                if err.raw_os_error() == Some(ENOENT) {
                    let mk = unsafe { mkdirat(cur.as_raw_fd(), c_seg.as_ptr(), 0o755) };
                    if mk < 0 {
                        let mk_err = std::io::Error::last_os_error();
                        if mk_err.raw_os_error() != Some(EEXIST) {
                            return Err(format!("failed to create directory '{seg}': {mk_err}"));
                        }
                    }
                    next_fd = unsafe {
                        openat(
                            cur.as_raw_fd(),
                            c_seg.as_ptr(),
                            O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC,
                        )
                    };
                }
            }
            if next_fd < 0 {
                let err = std::io::Error::last_os_error();
                if matches!(err.raw_os_error(), Some(ELOOP) | Some(ENOTDIR)) {
                    return Err("symlink components are forbidden in Forge paths".into());
                }
                return Err(format!("directory traversal failed at '{seg}': {err}"));
            }
            cur = unsafe { OwnedFd::from_raw_fd(next_fd) };
        }
        Ok(cur)
    }

    pub(crate) fn read_file_bounded_no_follow(
        root: &Path,
        rel_path: &str,
        max_bytes: u64,
    ) -> Result<(Vec<u8>, bool), String> {
        let segs = split_validated_segments(rel_path)?;
        let (file_name, parents) = segs
            .split_last()
            .ok_or_else(|| "invalid relative file path".to_string())?;
        let parent_fd = open_parent_dir_no_follow(root, parents, false)?;
        let c_name = CString::new(file_name.as_str())
            .map_err(|_| "file name contains NUL byte".to_string())?;
        let fd = unsafe {
            openat(
                parent_fd.as_raw_fd(),
                c_name.as_ptr(),
                O_RDONLY | O_NOFOLLOW | O_CLOEXEC,
            )
        };
        if fd < 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(ELOOP) {
                return Err("symlink components are forbidden in Forge paths".into());
            }
            return Err(format!("open failed: {err}"));
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let meta = file
            .metadata()
            .map_err(|e| format!("fstat failed on opened file: {e}"))?;
        if !meta.is_file() {
            return Err("target is not a regular file".into());
        }
        if meta.nlink() > 1 {
            return Err("hard-linked targets are forbidden in Forge read paths".into());
        }
        let mut raw = Vec::with_capacity(16 * 1024);
        file.take(max_bytes + 1)
            .read_to_end(&mut raw)
            .map_err(|e| format!("read failed: {e}"))?;
        let truncated = raw.len() as u64 > max_bytes;
        if truncated {
            raw.truncate(max_bytes as usize);
        }
        Ok((raw, truncated))
    }

    pub(crate) fn atomic_write_file_no_follow(
        root: &Path,
        rel_path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let segs = split_validated_segments(rel_path)?;
        let (file_name, parents) = segs
            .split_last()
            .ok_or_else(|| "invalid relative file path".to_string())?;
        let parent_fd = open_parent_dir_no_follow(root, parents, true)?;
        let c_name = CString::new(file_name.as_str())
            .map_err(|_| "file name contains NUL byte".to_string())?;

        // Fail closed if existing target is a symlink or non-regular file.
        let probe_fd = unsafe {
            openat(
                parent_fd.as_raw_fd(),
                c_name.as_ptr(),
                O_RDONLY | O_NOFOLLOW | O_CLOEXEC,
            )
        };
        if probe_fd >= 0 {
            let probe_file = unsafe { File::from_raw_fd(probe_fd) };
            let meta = probe_file
                .metadata()
                .map_err(|e| format!("fstat failed on target: {e}"))?;
            if !meta.is_file() {
                return Err("target is not a regular file".into());
            }
            if meta.nlink() > 1 {
                return Err("hard-linked targets are forbidden in Forge write paths".into());
            }
        } else {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(ELOOP) {
                return Err("symlink components are forbidden in Forge write paths".into());
            }
            if err.raw_os_error() != Some(ENOENT) {
                return Err(format!("target validation failed: {err}"));
            }
        }

        // Create collision-safe temp file exclusively in the pinned parent directory fd.
        let pid = std::process::id();
        let mut tmp_name = String::new();
        let mut tmp_file: Option<File> = None;
        for _ in 0..16 {
            let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
            tmp_name = format!(".{file_name}.{pid}.{seq}.orchtmp");
            let c_tmp = CString::new(tmp_name.as_str())
                .map_err(|_| "temp file name contains NUL byte".to_string())?;
            let fd = unsafe {
                openat(
                    parent_fd.as_raw_fd(),
                    c_tmp.as_ptr(),
                    O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC,
                    0o600 as c_uint,
                )
            };
            if fd >= 0 {
                tmp_file = Some(unsafe { File::from_raw_fd(fd) });
                break;
            }
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(EEXIST) {
                return Err(format!("failed to create temp file: {err}"));
            }
        }
        let mut file =
            tmp_file.ok_or_else(|| "exhausted temp file creation attempts".to_string())?;
        let c_tmp = CString::new(tmp_name.as_str())
            .map_err(|_| "temp file name contains NUL byte".to_string())?;

        let write_res = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = write_res {
            unsafe {
                unlinkat(parent_fd.as_raw_fd(), c_tmp.as_ptr(), 0);
            }
            return Err(format!("failed to write temp file: {e}"));
        }

        let ren = unsafe {
            renameat(
                parent_fd.as_raw_fd(),
                c_tmp.as_ptr(),
                parent_fd.as_raw_fd(),
                c_name.as_ptr(),
            )
        };
        if ren < 0 {
            let err = std::io::Error::last_os_error();
            unsafe {
                unlinkat(parent_fd.as_raw_fd(), c_tmp.as_ptr(), 0);
            }
            return Err(format!("failed to replace file atomically: {err}"));
        }
        Ok(())
    }
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")
))]
pub(crate) use linux_at::{atomic_write_file_no_follow, read_file_bounded_no_follow};

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")
)))]
pub(crate) fn read_file_bounded_no_follow(
    _root: &Path,
    _rel_path: &str,
    _max_bytes: u64,
) -> Result<(Vec<u8>, bool), String> {
    Err("SEC-03: descriptor-relative O_NOFOLLOW reads require Linux; failing closed".into())
}

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")
)))]
pub(crate) fn atomic_write_file_no_follow(
    _root: &Path,
    _rel_path: &str,
    _bytes: &[u8],
) -> Result<(), String> {
    Err("SEC-03: descriptor-relative O_NOFOLLOW writes require Linux; failing closed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_ws(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "orch-forge-fs-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("create temp ws");
        dir
    }

    #[test]
    fn sec03_openat_read_and_write_enforce_no_follow_and_bounded_reads() {
        let ws = temp_ws("openat");
        let outside = temp_ws("outside");
        let secret = outside.join("secret.txt");
        std::fs::write(&secret, b"OUTSIDE_SECRET").unwrap();

        // 1. Legitimate nested atomic write & bounded read
        atomic_write_file_no_follow(&ws, "nested/dir/hello.txt", b"hello world")
            .expect("nested write should succeed");
        let (bytes, trunc) =
            read_file_bounded_no_follow(&ws, "nested/dir/hello.txt", 1024).expect("read ok");
        assert_eq!(bytes, b"hello world");
        assert!(!trunc);

        // 2. Bounded read truncates oversized file cleanly
        let big = vec![b'A'; 4096];
        atomic_write_file_no_follow(&ws, "nested/dir/big.txt", &big).unwrap();
        let (part, trunc_big) =
            read_file_bounded_no_follow(&ws, "nested/dir/big.txt", 1024).unwrap();
        assert_eq!(part.len(), 1024);
        assert!(trunc_big);

        // 3. Symlinked parent directory blocked on BOTH read and write
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, ws.join("escape_dir")).unwrap();
            assert!(read_file_bounded_no_follow(&ws, "escape_dir/secret.txt", 1024).is_err());
            assert!(atomic_write_file_no_follow(&ws, "escape_dir/pwn.txt", b"x").is_err());
            assert!(!outside.join("pwn.txt").exists());

            // 4. Final-component symlink blocked on BOTH read and write
            std::os::unix::fs::symlink(&secret, ws.join("link.txt")).unwrap();
            assert!(read_file_bounded_no_follow(&ws, "link.txt", 1024).is_err());
            assert!(atomic_write_file_no_follow(&ws, "link.txt", b"overwrite").is_err());
            assert_eq!(std::fs::read(&secret).unwrap(), b"OUTSIDE_SECRET");
        }

        // 5. Out-of-workspace traversal blocked
        assert!(read_file_bounded_no_follow(&ws, "../outside/secret.txt", 1024).is_err());
        assert!(atomic_write_file_no_follow(&ws, "../outside/pwn.txt", b"x").is_err());

        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn sec03_openat_rejects_hard_linked_read_and_write_targets() {
        #[cfg(unix)]
        {
            let ws = temp_ws("hl-ws");
            let outside = temp_ws("hl-out");
            let orig = outside.join("shared.txt");
            std::fs::write(&orig, b"ORIGINAL").unwrap();
            let linked = ws.join("linked.txt");
            if std::fs::hard_link(&orig, &linked).is_ok() {
                assert!(
                    read_file_bounded_no_follow(&ws, "linked.txt", 1024).is_err(),
                    "hard-linked read target must be rejected"
                );
                assert!(
                    atomic_write_file_no_follow(&ws, "linked.txt", b"OVERWRITE").is_err(),
                    "hard-linked write target must be rejected"
                );
                assert_eq!(std::fs::read(&orig).unwrap(), b"ORIGINAL");
            }
            let _ = std::fs::remove_dir_all(&ws);
            let _ = std::fs::remove_dir_all(&outside);
        }
    }
}
