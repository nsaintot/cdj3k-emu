//! Installs a `.UPD` with the firmware's own updater.
//!
//! The install guest stands in for a deck's recovery system. It boots the
//! emulator's kernel with `bootstrap.cpio.gz` (built from `guest/bootstrap/`),
//! opens the update file, runs the package's `usb_update.sh` against the slot's
//! blank eMMC, and copies the kernel that the deck would boot next onto a
//! handback disk.
//!
//! Handback disk:
//!
//! | Offset | Size | Content |
//! |---|---|---|
//! | 0 | 4 KiB | The job header from the host, replaced by the result header from the guest |
//! | 1 MiB | `size` | The installed kernel |
//!
//! Both headers are lines of text padded with zero bytes: a first line naming
//! the format, `<field> <value>` lines, and `end`.
//!
//! - Job, `CDJ3K-INSTALL-JOB 1`: one `key <base64>` line per keyfile to try.
//!   A job with no key line installs from an ISO 9660 image.
//! - Result, `CDJ3K-INSTALL-RESULT 1`: `status` is `ok`, `failed`, `no-key`
//!   or `malformed`. An `ok` result adds `kernel` (`image`, a plain arm64
//!   Image, or `fit`, a FIT boot partition), `size` in bytes, and `release`
//!   from the package's `images/release.txt`.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use base64::Engine;

use crate::error::ExtractError;
use crate::luks::LuksKey;

/// The install guest's root file system, in the bundled resources.
pub const BOOTSTRAP: &str = "bootstrap.cpio.gz";

// guest/bootstrap/init hard-codes these wire values (HEADER_LEN,
// PAYLOAD_OFFSET, the two magics, and the console prefixes below); change both
// files together.
const HEADER_LEN: usize = 4096;
const PAYLOAD_OFFSET: u64 = 1 << 20;
/// The handback disk's size: room for the largest kernel handed back, a
/// CDJ-1500X boot partition of 256 MiB, plus 32 MiB of headroom.
const HANDBACK_LEN: u64 = PAYLOAD_OFFSET + (288 << 20);
/// The scratch disk's size: room for the unpacked package, a nested CDJ-3000
/// package and the updater's temporary files.
const SCRATCH_LEN: u64 = 4 << 30;

const JOB_MAGIC: &str = "CDJ3K-INSTALL-JOB 1";
const RESULT_MAGIC: &str = "CDJ3K-INSTALL-RESULT 1";
/// Console lines the guest init prints about its progress start with this.
pub const PROGRESS_PREFIX: &str = "=== install: ";
/// Console lines the firmware's updater prints start with this.
pub const UPDATER_PREFIX: &str = "=== updater: ";

/// How many trailing console lines a failure keeps for the error message.
const CONSOLE_TAIL: usize = 40;

/// The disks of the install guest. The runner attaches them as virtio-mmio
/// devices in this order: handback, scratch, update (read-only), eMMC (qcow2).
pub struct InstallDisks<'a> {
    pub handback: &'a Path,
    pub scratch: &'a Path,
    pub update: &'a Path,
    pub emmc: &'a Path,
}

/// Boots the install guest. Implemented by the caller, which owns QEMU.
pub trait InstallRunner {
    /// Boots `kernel` with `initramfs` and `disks`, appends `cmdline` to the
    /// kernel command line, passes each console line to `on_line` as it
    /// arrives, and returns the console output once the guest has powered off.
    fn run_install(
        &self,
        kernel: &Path,
        initramfs: &Path,
        disks: &InstallDisks,
        cmdline: &str,
        on_line: &dyn Fn(&str),
    ) -> Result<String, String>;
}

/// One install: the update file, the slot it goes to, and the guest to run.
pub struct Install<'a> {
    /// The `.UPD`, or an ISO 9660 image when `key` is `None`.
    pub update: &'a Path,
    pub key: Option<&'a LuksKey>,
    /// The slot's blank eMMC (qcow2).
    pub emmc: &'a Path,
    /// N in the guest's `/dev/mmcblkN`, as the deck names its eMMC.
    pub emmc_index: u32,
    /// The SoC serial the guest reports in `/proc/cpuinfo`, 16 hex digits.
    /// The updater keys the cabinet for it.
    pub serial: &'a str,
    /// The emulator's kernel, which the install guest boots.
    pub kernel: &'a Path,
    /// The install guest's root file system (`bootstrap.cpio.gz`).
    pub bootstrap: &'a Path,
    /// Where the handback and scratch disks are created and deleted.
    pub work_dir: &'a Path,
    pub runner: &'a dyn InstallRunner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelKind {
    /// A plain arm64 `Image` with the initramfs built in (CDJ-3000, CDJ-3000X).
    Image,
    /// A FIT boot partition whose `ramdisk` image is the initramfs (CDJ-1500X).
    Fit,
}

/// What a finished install reports.
#[derive(Debug, PartialEq, Eq)]
pub struct Installed {
    pub kernel: KernelKind,
    /// The firmware release, such as `1.83`, when the package names one.
    pub release: Option<String>,
}

#[derive(Debug)]
pub enum InstallError {
    Io(io::Error),
    /// The guest did not start or did not power off.
    Guest(String),
    /// The keyfiles do not fit in the job header.
    KeyTooLong,
    /// The guest opened the update file with none of the keys.
    NoKey,
    /// The guest reported a failure. `console` is the end of its output.
    Failed {
        status: String,
        console: String,
    },
    /// The guest powered off without writing a result.
    NoResult {
        console: String,
    },
    /// The result header does not parse.
    Malformed(&'static str),
    Extract(ExtractError),
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Guest(e) => write!(f, "the install guest failed: {e}"),
            Self::KeyTooLong => write!(f, "the key is too long"),
            Self::NoKey => write!(f, "the key does not open the update file"),
            Self::Failed { status, console } => {
                write!(f, "the install guest reports \"{status}\":\n{console}")
            }
            Self::NoResult { console } => {
                write!(f, "the install guest stopped without a result:\n{console}")
            }
            Self::Malformed(why) => write!(f, "the install result is malformed: {why}"),
            Self::Extract(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for InstallError {}

impl From<io::Error> for InstallError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<ExtractError> for InstallError {
    fn from(e: ExtractError) -> Self {
        Self::Extract(e)
    }
}

/// Runs the install guest and writes the initramfs of the installed firmware
/// to `initramfs_out`, as an uncompressed cpio for an `Image` kernel or as the
/// FIT's ramdisk. `log` receives the guest's progress lines.
pub fn install(
    job: &Install,
    initramfs_out: &Path,
    log: &dyn Fn(&str),
) -> Result<Installed, InstallError> {
    let handback = job.work_dir.join("install-handback.img");
    let scratch = job.work_dir.join("install-scratch.img");
    let result = run_guest(job, &handback, &scratch, log).and_then(|(installed, size)| {
        extract_initramfs(&handback, installed.kernel, size, initramfs_out)?;
        Ok(installed)
    });
    let _ = std::fs::remove_file(&scratch);
    let _ = std::fs::remove_file(&handback);
    result
}

fn run_guest(
    job: &Install,
    handback: &Path,
    scratch: &Path,
    log: &dyn Fn(&str),
) -> Result<(Installed, u64), InstallError> {
    let keys = job.key.map(LuksKey::candidates).unwrap_or_default();
    let header = job_header(&keys)?;
    File::create(scratch)?.set_len(SCRATCH_LEN)?;
    let mut disk = File::create(handback)?;
    disk.set_len(HANDBACK_LEN)?;
    disk.write_all(&header)?;
    drop(disk);

    let disks = InstallDisks {
        handback,
        scratch,
        update: job.update,
        emmc: job.emmc,
    };
    let on_line = |line: &str| {
        let line = line.trim_end();
        if let Some(progress) = line.strip_prefix(PROGRESS_PREFIX) {
            log(progress);
        } else if let Some(updater) = line.strip_prefix(UPDATER_PREFIX) {
            log(&format!("updater: {updater}"));
        }
    };
    let console = job
        .runner
        .run_install(job.kernel, job.bootstrap, &disks, &cmdline(job), &on_line)
        .map_err(InstallError::Guest)?;

    let mut header = vec![0u8; HEADER_LEN];
    File::open(handback)?.read_exact(&mut header)?;
    match parse_result(&header)? {
        Reply::Installed(installed, size) => Ok((installed, size)),
        Reply::Status(status) if status == "no-key" => Err(InstallError::NoKey),
        Reply::Status(status) => Err(InstallError::Failed {
            status,
            console: tail(&console, CONSOLE_TAIL),
        }),
        Reply::Missing => Err(InstallError::NoResult {
            console: tail(&console, CONSOLE_TAIL),
        }),
    }
}

/// The kernel parameters the guest init reads.
fn cmdline(job: &Install) -> String {
    format!(
        "rdinit=/init cdj3k.serial={} virtio_blk.emmc_index={}",
        job.serial, job.emmc_index
    )
}

/// The job header: the format line, one line per key, `end`, zero padding.
fn job_header(keys: &[Vec<u8>]) -> Result<Vec<u8>, InstallError> {
    let mut text = format!("{JOB_MAGIC}\n");
    for key in keys {
        let encoded = base64::engine::general_purpose::STANDARD.encode(key);
        text.push_str(&format!("key {encoded}\n"));
    }
    text.push_str("end\n");
    let mut header = text.into_bytes();
    if header.len() > HEADER_LEN {
        return Err(InstallError::KeyTooLong);
    }
    header.resize(HEADER_LEN, 0);
    Ok(header)
}

#[derive(Debug, PartialEq, Eq)]
enum Reply {
    /// The install finished; the kernel payload is this many bytes.
    Installed(Installed, u64),
    /// The install stopped with this status.
    Status(String),
    /// The header holds no result, as when the guest never got that far.
    Missing,
}

fn parse_result(header: &[u8]) -> Result<Reply, InstallError> {
    let end = header.iter().position(|b| *b == 0).unwrap_or(header.len());
    let Ok(text) = std::str::from_utf8(&header[..end]) else {
        return Ok(Reply::Missing);
    };
    let mut lines = text.lines();
    if lines.next() != Some(RESULT_MAGIC) {
        return Ok(Reply::Missing);
    }
    let (mut status, mut kernel, mut size, mut release) = (None, None, None, None);
    for line in lines.take_while(|l| *l != "end") {
        let (field, value) = line.split_once(' ').unwrap_or((line, ""));
        match field {
            "status" => status = Some(value),
            "kernel" => kernel = Some(value),
            "size" => size = Some(value),
            "release" => release = Some(value).filter(|v| !v.is_empty()),
            _ => {}
        }
    }
    match status {
        Some("ok") => {}
        Some(other) => return Ok(Reply::Status(other.to_string())),
        None => return Err(InstallError::Malformed("no status")),
    }
    let kernel = match kernel {
        Some("image") => KernelKind::Image,
        Some("fit") => KernelKind::Fit,
        _ => return Err(InstallError::Malformed("no known kernel kind")),
    };
    let size = size
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|s| (1..=HANDBACK_LEN - PAYLOAD_OFFSET).contains(s))
        .ok_or(InstallError::Malformed(
            "the kernel size is missing or too large",
        ))?;
    let release = release.map(str::to_string);
    Ok(Reply::Installed(Installed { kernel, release }, size))
}

/// Writes the initramfs of the kernel at `PAYLOAD_OFFSET` in `handback`.
fn extract_initramfs(
    handback: &Path,
    kind: KernelKind,
    size: u64,
    out: &Path,
) -> Result<(), ExtractError> {
    let mut disk = File::open(handback)?;
    disk.seek(SeekFrom::Start(PAYLOAD_OFFSET))?;
    let mut kernel = vec![0u8; size as usize];
    disk.read_exact(&mut kernel)?;
    let initramfs = match kind {
        KernelKind::Image => crate::initramfs::embedded_initramfs(&kernel).ok_or_else(|| {
            ExtractError::Missing("the installed kernel has no embedded cpio initramfs".to_string())
        })?,
        KernelKind::Fit => crate::fit::image(&kernel, "ramdisk")?.to_vec(),
    };
    std::fs::write(out, initramfs)?;
    Ok(())
}

fn tail(s: &str, lines: usize) -> String {
    let all: Vec<&str> = s.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests;
