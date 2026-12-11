use std::cell::RefCell;

use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};

use super::*;

const CPIO: &[u8] = b"070701 a synthetic cpio archive";

fn result_header(lines: &str) -> Vec<u8> {
    let mut h = format!("{RESULT_MAGIC}\n{lines}end\n").into_bytes();
    h.resize(HEADER_LEN, 0);
    h
}

/// A kernel Image with a gzipped cpio inside, as Pioneer builds them.
fn image_kernel() -> Vec<u8> {
    let mut gz = GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(CPIO).unwrap();
    let mut kernel = b"MZ\0\0 synthetic arm64 Image ARMd".to_vec();
    kernel.extend(gz.finish().unwrap());
    kernel.extend([0u8; 64]);
    kernel
}

/// A boot partition: a FIT whose ramdisk is `CPIO`, then unused space.
fn fit_partition() -> Vec<u8> {
    let hash: [u8; 32] = Sha256::digest(CPIO).into();
    let mut part = crate::fit::tests::fit_with(CPIO, hash, false, "hash");
    part.resize(part.len() + 4096, 0);
    part
}

/// Stands in for the install guest: records what it was given, then writes
/// `header` and `payload` onto the handback disk.
struct FakeGuest {
    header: Vec<u8>,
    payload: Vec<u8>,
    console: String,
    seen: RefCell<Option<Seen>>,
}

/// The job header, kernel parameters and disk file names the guest was given.
struct Seen {
    job: Vec<u8>,
    cmdline: String,
    disks: [String; 4],
}

impl FakeGuest {
    fn new(header: Vec<u8>, payload: Vec<u8>) -> Self {
        Self {
            header,
            payload,
            console: format!(
                "boot\n{PROGRESS_PREFIX}running usb_update.sh\r\n{UPDATER_PREFIX}UPDATE successfully finished.\nPOWER OFF\n"
            ),
            seen: RefCell::new(None),
        }
    }
}

impl InstallRunner for FakeGuest {
    fn run_install(
        &self,
        _kernel: &Path,
        _initramfs: &Path,
        disks: &InstallDisks,
        cmdline: &str,
        on_line: &dyn Fn(&str),
    ) -> Result<String, String> {
        let mut job = vec![0u8; HEADER_LEN];
        let mut disk = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(disks.handback)
            .unwrap();
        disk.read_exact(&mut job).unwrap();
        let names = [disks.handback, disks.scratch, disks.update, disks.emmc]
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
        *self.seen.borrow_mut() = Some(Seen {
            job,
            cmdline: cmdline.to_string(),
            disks: names,
        });
        disk.seek(SeekFrom::Start(0)).unwrap();
        disk.write_all(&self.header).unwrap();
        disk.seek(SeekFrom::Start(PAYLOAD_OFFSET)).unwrap();
        disk.write_all(&self.payload).unwrap();
        self.console.lines().for_each(on_line);
        Ok(self.console.clone())
    }
}

struct Dir(std::path::PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cdj3k-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(
    dir: &Dir,
    guest: &FakeGuest,
    key: Option<&LuksKey>,
) -> (Result<Installed, InstallError>, Vec<String>) {
    let logged = RefCell::new(Vec::new());
    let job = Install {
        update: Path::new("/fw/CDJ3000Xv183.UPD"),
        key,
        emmc: Path::new("/slot/emmc.qcow2"),
        emmc_index: 1,
        serial: "0123456789abcdef",
        kernel: Path::new("/res/Image"),
        bootstrap: Path::new("/res/bootstrap.cpio.gz"),
        work_dir: &dir.0,
        runner: guest,
    };
    let out = dir.0.join("initramfs.cpio");
    let result = install(&job, &out, &|line| {
        logged.borrow_mut().push(line.to_string())
    });
    if result.is_ok() {
        assert_eq!(std::fs::read(&out).unwrap(), CPIO);
    }
    (result, logged.into_inner())
}

#[test]
fn the_job_header_lists_every_key_in_base64() {
    let header = job_header(&[b"vendor".to_vec(), vec![0xff, 0x00]]).unwrap();
    assert_eq!(header.len(), HEADER_LEN);
    let end = header.iter().position(|b| *b == 0).unwrap();
    assert_eq!(
        std::str::from_utf8(&header[..end]).unwrap(),
        "CDJ3K-INSTALL-JOB 1\nkey dmVuZG9y\nkey /wA=\nend\n"
    );
    assert!(header[end..].iter().all(|b| *b == 0));
}

#[test]
fn an_iso_install_sends_no_key() {
    let header = job_header(&[]).unwrap();
    assert!(header.starts_with(b"CDJ3K-INSTALL-JOB 1\nend\n\0"));
}

#[test]
fn a_key_too_long_for_the_header_is_refused() {
    assert!(matches!(
        job_header(&[vec![7u8; HEADER_LEN]]),
        Err(InstallError::KeyTooLong)
    ));
}

#[test]
fn results_parse_into_kernel_size_and_release() {
    assert_eq!(
        parse_result(&result_header(
            "status ok\nkernel image\nsize 4096\nrelease 1.83\n"
        ))
        .unwrap(),
        Reply::Installed(
            Installed {
                kernel: KernelKind::Image,
                release: Some("1.83".into())
            },
            4096
        )
    );
    assert_eq!(
        parse_result(&result_header("status ok\nkernel fit\nsize 12\nrelease \n")).unwrap(),
        Reply::Installed(
            Installed {
                kernel: KernelKind::Fit,
                release: None
            },
            12
        )
    );
    assert_eq!(
        parse_result(&result_header("status failed\n")).unwrap(),
        Reply::Status("failed".into())
    );
}

#[test]
fn a_disk_without_a_result_reads_as_missing() {
    assert_eq!(parse_result(&[0u8; HEADER_LEN]).unwrap(), Reply::Missing);
    let job = job_header(&[b"k".to_vec()]).unwrap();
    assert_eq!(parse_result(&job).unwrap(), Reply::Missing);
    assert_eq!(parse_result(&[0xffu8; HEADER_LEN]).unwrap(), Reply::Missing);
}

#[test]
fn a_result_with_a_bad_kernel_or_size_is_malformed() {
    for lines in [
        "kernel image\nsize 1\n",
        "status ok\nkernel zimage\nsize 1\n",
        "status ok\nkernel image\n",
        "status ok\nkernel image\nsize 0\n",
        "status ok\nkernel image\nsize 9999999999\n",
        "status ok\nkernel image\nsize -1\n",
    ] {
        assert!(
            matches!(
                parse_result(&result_header(lines)),
                Err(InstallError::Malformed(_))
            ),
            "{lines:?}"
        );
    }
}

#[test]
fn an_image_install_hands_back_its_initramfs() {
    let dir = Dir::new("image");
    let kernel = image_kernel();
    let guest = FakeGuest::new(
        result_header(&format!(
            "status ok\nkernel image\nsize {}\nrelease 1.83\n",
            kernel.len()
        )),
        kernel,
    );
    let key = LuksKey::from_bytes(b"dmVuZG9y".to_vec());
    let (result, logged) = run(&dir, &guest, Some(&key));
    assert_eq!(
        result.unwrap(),
        Installed {
            kernel: KernelKind::Image,
            release: Some("1.83".into())
        }
    );
    assert_eq!(
        logged,
        [
            "running usb_update.sh",
            "updater: UPDATE successfully finished."
        ]
    );

    let Seen {
        job,
        cmdline,
        disks,
    } = guest.seen.borrow_mut().take().unwrap();
    assert!(job.starts_with(b"CDJ3K-INSTALL-JOB 1\nkey ZG1WdVpHOXk=\nkey dmVuZG9y\nend\n"));
    assert_eq!(
        cmdline,
        "rdinit=/init cdj3k.serial=0123456789abcdef virtio_blk.emmc_index=1"
    );
    assert_eq!(
        disks,
        [
            "install-handback.img",
            "install-scratch.img",
            "CDJ3000Xv183.UPD",
            "emmc.qcow2"
        ]
    );
    let left: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["initramfs.cpio"], "the work disks are deleted");
}

#[test]
fn a_fit_install_hands_back_the_ramdisk() {
    let dir = Dir::new("fit");
    let part = fit_partition();
    let guest = FakeGuest::new(
        result_header(&format!(
            "status ok\nkernel fit\nsize {}\nrelease 1.21\n",
            part.len()
        )),
        part,
    );
    let (result, _) = run(&dir, &guest, None);
    assert_eq!(result.unwrap().kernel, KernelKind::Fit);
    let seen = guest.seen.borrow_mut().take().unwrap();
    assert!(seen.job.starts_with(b"CDJ3K-INSTALL-JOB 1\nend\n"));
}

#[test]
fn failures_carry_the_status_and_the_console() {
    let dir = Dir::new("fail");
    let (result, _) = run(
        &dir,
        &FakeGuest::new(result_header("status no-key\n"), Vec::new()),
        None,
    );
    assert!(matches!(result, Err(InstallError::NoKey)));

    let (result, _) = run(
        &dir,
        &FakeGuest::new(result_header("status failed\n"), Vec::new()),
        None,
    );
    match result {
        Err(InstallError::Failed { status, console }) => {
            assert_eq!(status, "failed");
            assert!(console.contains("UPDATE successfully finished."));
        }
        other => panic!("{other:?}"),
    }

    let (result, _) = run(&dir, &FakeGuest::new(Vec::new(), Vec::new()), None);
    assert!(matches!(result, Err(InstallError::NoResult { .. })));
    let left = std::fs::read_dir(&dir.0).unwrap().count();
    assert_eq!(left, 0, "a failed install leaves no disks behind");
}

#[test]
fn a_kernel_without_an_initramfs_is_an_extract_error() {
    let dir = Dir::new("noinitrd");
    let guest = FakeGuest::new(
        result_header("status ok\nkernel image\nsize 64\n"),
        vec![0u8; 64],
    );
    let (result, _) = run(&dir, &guest, None);
    assert!(matches!(result, Err(InstallError::Extract(_))));
}
