//! Booting the short-lived guests that install firmware.
//!
//! `cdj3k-emu-firmware` describes two boots but cannot start them, because
//! QEMU is part of this crate. This module provides the runners it needs:
//!
//! - [`InstallRunner`]: the install guest runs the firmware's own updater
//!   against the slot's blank eMMC and hands back the installed kernel.
//! - [`GuestRunner`]: the provisioning guest patches the initramfs and hands
//!   back the result on a scratch disk.
//!
//! Both boots differ from a player launch: they have no displays, sockets,
//! audio or networking, and power off when done.

use std::path::Path;
use std::time::Duration;

use cdj3k_emu_firmware::{GuestRunner, InstallDisks, InstallRunner};
use cdj3k_emu_platform::host::{self, Accelerator};

/// How long to wait before assuming the provisioning guest will never power
/// off. The timeout is generous because the work is slow under TCG: the guest
/// unpacks a 150 MiB initramfs, runs the patch set and tars the result.
const PROVISION_TIMEOUT: Duration = Duration::from_secs(600);

/// How long to wait for the install guest. The updater takes about a minute
/// with a hypervisor; under TCG it decrypts and writes the package many times
/// slower.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(3600);

/// Boots the install and provisioning guests with the emulator's own QEMU.
pub struct QemuGuestRunner {
    /// The accelerators to try, fastest first. Software emulation follows
    /// them.
    ///
    /// The rootfs boots in 1.1 s with the in-kernel vGIC, 1.8 s with the
    /// emulated one, and 29.6 s under TCG.
    pub accelerators: Vec<Accelerator>,
    /// Provision passwordless root SSH into the guest. The provisioning boot
    /// gets `cdj3k.ssh=1`, which the patch dispatcher reads as `ENABLE_SSH`.
    pub ssh: bool,
}

impl Default for QemuGuestRunner {
    fn default() -> Self {
        Self {
            accelerators: host::accelerators().unwrap_or_default(),
            ssh: false,
        }
    }
}

impl GuestRunner for QemuGuestRunner {
    fn run(&self, kernel: &Path, initramfs: &Path, scratch: &Path) -> Result<(), String> {
        let output = self.run_on_ladder(
            PROVISION_TIMEOUT,
            |accel| provisioning_argv(accel, kernel, initramfs, scratch, self.ssh),
            &|_| {},
        )?;
        cdj3k_emu_firmware::initramfs_guest::guest_outcome(&output)
            .map_err(|why| format!("{why}:\n{}", tail(&output, 20)))
    }
}

impl InstallRunner for QemuGuestRunner {
    fn run_install(
        &self,
        kernel: &Path,
        initramfs: &Path,
        disks: &InstallDisks,
        cmdline: &str,
        on_line: &dyn Fn(&str),
    ) -> Result<String, String> {
        self.run_on_ladder(
            INSTALL_TIMEOUT,
            |accel| install_argv(accel, kernel, initramfs, disks, cmdline),
            on_line,
        )
    }
}

impl QemuGuestRunner {
    /// Runs the guest on each rung of the ladder until QEMU accepts one, and
    /// returns its output. QEMU exits when it cannot get the requested
    /// acceleration. A shipped build has the entitlement and stops on the
    /// first rung.
    fn run_on_ladder(
        &self,
        timeout: Duration,
        argv: impl Fn(Option<Accelerator>) -> Vec<String>,
        on_line: &dyn Fn(&str),
    ) -> Result<String, String> {
        let mut output = String::new();
        for accel in self.ladder() {
            output = spawn_qemu(&argv(accel), timeout, on_line)?;
            match refused(&output) {
                Some(reason) => eprintln!(
                    "[provision] {accel:?} is unavailable ({reason}); trying the next accelerator."
                ),
                None => break,
            }
        }
        Ok(output)
    }

    /// The rungs to try: each accelerator, then software emulation (`None`).
    fn ladder(&self) -> Vec<Option<Accelerator>> {
        self.accelerators
            .iter()
            .copied()
            .map(Some)
            .chain([None])
            .collect()
    }
}

/// Why QEMU refused to start, when the reason is the accelerator.
///
/// A build without the entitlement reports a missing vGIC instead of the
/// missing entitlement, because upstream QEMU ignores the HV_DENIED that
/// `hv_vm_create` returns. Both messages have to be recognised.
fn refused(output: &str) -> Option<&'static str> {
    if output.contains("error creating platform VGIC") || output.contains("HV_NO_DEVICE") {
        Some("no in-kernel vGIC; the build may not carry com.apple.security.hypervisor")
    } else if output.contains("Could not access HVF")
        || output.contains("failed to initialize KVM")
        || output.contains("Could not access KVM kernel module")
    {
        Some("no hypervisor")
    } else if output.contains("invalid accelerator") {
        // This QEMU was built without the accelerator; move to the next rung
        // instead of reporting a missing rootfs.
        Some("this QEMU was not built with that accelerator")
    } else {
        None
    }
}

/// The QEMU command line for a provisioning boot.
fn provisioning_argv(
    accel: Option<Accelerator>,
    kernel: &Path,
    initramfs: &Path,
    scratch: &Path,
    ssh: bool,
) -> Vec<String> {
    let mut args = base_argv(accel, kernel, initramfs);
    args.extend([
        // Attach the disk over MMIO: `if=virtio` would build a virtio-blk-pci,
        // which needs a PXE romfile that the bundled QEMU does not carry. The
        // player attaches its disks the same way.
        //
        // The guest sees the disk as mmcblk1, because the kernel renames
        // virtio-blk devices so that the firmware finds its eMMC.
        "-drive".into(),
        format!("file={},format=raw,if=none,id=handback", scratch.display()),
        "-device".into(),
        "virtio-blk-device,drive=handback".into(),
        "-append".into(),
        format!(
            "root=/dev/ram0 rdinit=/cdj3k-init console=ttyAMA0 loglevel=4 panic=5{}",
            if ssh { " cdj3k.ssh=1" } else { "" }
        ),
    ]);
    args
}

/// The QEMU command line for an install boot.
///
/// The disks are attached in the order [`InstallDisks`] lists them. The
/// guest kernel names them in reverse: the eMMC, created last, becomes
/// `mmcblkN` (`virtio_blk.emmc_index` in `cmdline`), the update file
/// `sdb`, the scratch disk `vdc` and the handback disk `vdd`.
fn install_argv(
    accel: Option<Accelerator>,
    kernel: &Path,
    initramfs: &Path,
    disks: &InstallDisks,
    cmdline: &str,
) -> Vec<String> {
    let mut args = base_argv(accel, kernel, initramfs);
    let drives = [
        (disks.handback, "raw", "handback", ""),
        (disks.scratch, "raw", "scratch", ""),
        (disks.update, "raw", "update", ",readonly=on"),
        (disks.emmc, "qcow2", "emmc", ""),
    ];
    for (path, format, id, extra) in drives {
        args.extend([
            "-drive".into(),
            format!(
                "file={},format={format},if=none,id={id}{extra}",
                path.display()
            ),
            "-device".into(),
            format!("virtio-blk-device,drive={id}"),
        ]);
    }
    args.extend([
        "-append".into(),
        format!("console=ttyAMA0 loglevel=4 panic=5 {cmdline}"),
    ]);
    args
}

/// The machine, CPU and boot files that both guests share.
///
/// `argv[0]` is the program name the in-process QEMU expects, matching
/// [`crate::config::QemuConfig::build_argv`].
fn base_argv(accel: Option<Accelerator>, kernel: &Path, initramfs: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "cdj3k-emu-qemu".into(),
        "-machine".into(),
        if accel.is_some_and(|a| a.in_kernel_gic) {
            "virt,gic-version=3,kernel-irqchip=on"
        } else {
            "virt,gic-version=3,kernel-irqchip=off"
        }
        .into(),
        "-m".into(),
        "2G".into(),
        // Use six cores to match the topology the player boots with. A patch
        // step can branch on the core count, and this rootfs is the one that
        // will run.
        "-smp".into(),
        "6".into(),
        "-nographic".into(),
        "-no-reboot".into(),
        // Turn the network off. By default the `virt` machine creates a
        // virtio-net-pci, which needs a PXE romfile that the bundled QEMU does
        // not carry, and this guest has nothing to talk to.
        "-nic".into(),
        "none".into(),
    ];
    match accel {
        Some(a) => args.extend(["-accel".into(), a.name.into(), "-cpu".into(), "host".into()]),
        None => args.extend(["-cpu".into(), "cortex-a72".into()]),
    }
    args.extend([
        "-kernel".into(),
        kernel.display().to_string(),
        "-initrd".into(),
        initramfs.display().to_string(),
    ]);
    args
}

/// Runs QEMU to its exit and returns its output: stdout then stderr.
///
/// Each stdout line goes to `on_line` on the calling thread as it arrives. The
/// pipes are read while QEMU runs, because a full pipe would stop it mid-boot.
fn spawn_qemu(
    argv: &[String],
    timeout: Duration,
    on_line: &dyn Fn(&str),
) -> Result<String, String> {
    let mut cmd = crate::qemu_exec::qemu_command(None)
        .map_err(|e| format!("could not locate QEMU: {e}"))?
        .with_argv(argv);

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start the guest: {e}"))?;

    crate::process::adopt(child.id());
    let (lines, received) = std::sync::mpsc::channel();
    let stdout = drain_lines(child.stdout.take(), lines);
    let stderr = drain(child.stderr.take());
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "the guest did not finish within {} s",
                        timeout.as_secs()
                    ));
                }
                if let Ok(line) = received.recv_timeout(Duration::from_millis(200)) {
                    on_line(&line);
                    received.try_iter().for_each(|line| on_line(&line));
                }
            }
            Err(e) => return Err(format!("waiting for the guest failed: {e}")),
        }
    }
    let stdout = stdout.join().unwrap_or_default();
    received.try_iter().for_each(|line| on_line(&line));
    Ok(format!("{stdout}{}", stderr.join().unwrap_or_default()))
}

/// Read `pipe` to its end on a thread of its own, sending each line to
/// `lines` as well.
fn drain_lines(
    pipe: Option<impl std::io::Read + Send + 'static>,
    lines: std::sync::mpsc::Sender<String>,
) -> std::thread::JoinHandle<String> {
    use std::io::BufRead;
    std::thread::spawn(move || {
        let mut all = String::new();
        let Some(pipe) = pipe else { return all };
        let mut reader = std::io::BufReader::new(pipe);
        let mut bytes = Vec::new();
        while matches!(reader.read_until(b'\n', &mut bytes), Ok(n) if n > 0) {
            let line = String::from_utf8_lossy(&bytes);
            all.push_str(&line);
            let _ = lines.send(line.trim_end().to_string());
            bytes.clear();
        }
        all
    })
}

/// Read `pipe` to its end on a thread of its own.
fn drain(pipe: Option<impl std::io::Read + Send + 'static>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn tail(s: &str, lines: usize) -> String {
    let all: Vec<&str> = s.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HVF_GIC: Option<Accelerator> = Some(Accelerator {
        name: "hvf",
        in_kernel_gic: true,
    });
    const HVF: Option<Accelerator> = Some(Accelerator {
        name: "hvf",
        in_kernel_gic: false,
    });
    const TCG: Option<Accelerator> = None;

    fn argv(accel: Option<Accelerator>) -> Vec<String> {
        provisioning_argv(
            accel,
            Path::new("/k/Image"),
            Path::new("/k/provision.cpio.gz"),
            Path::new("/k/scratch.img"),
            false,
        )
    }

    #[test]
    fn console_lines_arrive_one_by_one_and_whole() {
        let (lines, received) = std::sync::mpsc::channel();
        let pipe = std::io::Cursor::new(b"one\r\ntwo\nthree".to_vec());
        let all = drain_lines(Some(pipe), lines).join().unwrap();
        assert_eq!(all, "one\r\ntwo\nthree");
        assert_eq!(
            received.try_iter().collect::<Vec<_>>(),
            ["one", "two", "three"]
        );
    }

    #[test]
    fn the_guest_is_pointed_at_our_init_not_the_firmwares() {
        let a = argv(HVF).join(" ");
        assert!(a.contains("rdinit=/cdj3k-init"), "{a}");
        assert!(
            a.contains("-no-reboot"),
            "a guest that reboots never returns"
        );
    }

    #[test]
    fn the_scratch_disk_is_attached_over_mmio_not_pci() {
        let a = argv(HVF).join(" ");
        assert!(
            a.contains("file=/k/scratch.img,format=raw,if=none,id=handback"),
            "{a}"
        );
        // virtio-blk-pci wants a romfile the bundled QEMU has no copy of.
        assert!(a.contains("virtio-blk-device,drive=handback"), "{a}");
    }

    #[test]
    fn only_an_in_kernel_gic_rung_asks_for_one() {
        assert!(argv(HVF_GIC).join(" ").contains("kernel-irqchip=on"));
        for lower in [HVF, TCG] {
            assert!(argv(lower).join(" ").contains("kernel-irqchip=off"));
        }
    }

    #[test]
    fn only_the_bottom_rung_gives_up_the_hypervisor() {
        for accelerated in [HVF_GIC, HVF] {
            assert!(argv(accelerated).contains(&"hvf".to_string()));
        }
        assert!(!argv(TCG).contains(&"-accel".to_string()));
        assert!(argv(TCG).contains(&"cortex-a72".to_string()));
    }

    #[test]
    fn the_ladder_is_the_hosts_rungs_then_software_emulation() {
        let runner = QemuGuestRunner {
            accelerators: vec![HVF_GIC.unwrap(), HVF.unwrap()],
            ssh: false,
        };
        assert_eq!(runner.ladder(), vec![HVF_GIC, HVF, TCG]);
        let none = QemuGuestRunner {
            accelerators: Vec::new(),
            ssh: false,
        };
        assert_eq!(none.ladder(), vec![TCG]);
    }

    #[test]
    fn both_spellings_of_a_missing_entitlement_are_recognised() {
        // Upstream QEMU ignores the HV_DENIED from hv_vm_create, so a build
        // without the entitlement reports the vGIC instead.
        assert!(refused("cdj3k-emu-qemu: -accel hvf: error creating platform VGIC").is_some());
        assert!(refused("Error: ret = HV_NO_DEVICE (0xfae94006)").is_some());
        assert!(refused("-accel hvf: Could not access HVF. Is the executable signed").is_some());
        // This QEMU was built without the accelerator.
        assert!(
            refused("qemu-system-aarch64: -accel hvf: invalid accelerator hvf").is_some(),
            "an accelerator this build lacks must degrade, not fail the install"
        );
        assert!(refused("Could not access KVM kernel module: No such file").is_some());
        assert!(refused("=== cdj3k: handed back rc=0 ===").is_none());
    }

    #[test]
    fn argv0_is_the_program_name_the_in_process_qemu_expects() {
        assert_eq!(argv(HVF)[0], "cdj3k-emu-qemu");
    }

    /// The kernel command line requests SSH only when `ssh` is set.
    #[test]
    fn ssh_rides_the_command_line_only_when_asked() {
        let (k, i, s) = (
            Path::new("/k/Image"),
            Path::new("/k/p.cpio.gz"),
            Path::new("/k/s.img"),
        );
        assert!(!provisioning_argv(TCG, k, i, s, false)
            .join(" ")
            .contains("cdj3k.ssh"));
        let on = provisioning_argv(TCG, k, i, s, true);
        let append = on.iter().skip_while(|a| *a != "-append").nth(1).unwrap();
        assert!(append.ends_with(" cdj3k.ssh=1"), "{append}");
    }

    fn install(accel: Option<Accelerator>) -> Vec<String> {
        install_argv(
            accel,
            Path::new("/k/Image"),
            Path::new("/k/bootstrap.cpio.gz"),
            &InstallDisks {
                handback: Path::new("/w/handback.img"),
                scratch: Path::new("/w/scratch.img"),
                update: Path::new("/fw/CDJ3000Xv183.UPD"),
                emmc: Path::new("/s/emmc.qcow2"),
            },
            "rdinit=/init cdj3k.serial=0123456789abcdef virtio_blk.emmc_index=1",
        )
    }

    /// The guest names the disks by their order, so the eMMC goes last.
    #[test]
    fn the_install_disks_are_attached_in_the_order_the_guest_expects() {
        let a = install(HVF);
        let drives: Vec<&str> = a
            .iter()
            .zip(a.iter().skip(1))
            .filter(|(flag, _)| *flag == "-drive")
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(
            drives,
            [
                "file=/w/handback.img,format=raw,if=none,id=handback",
                "file=/w/scratch.img,format=raw,if=none,id=scratch",
                "file=/fw/CDJ3000Xv183.UPD,format=raw,if=none,id=update,readonly=on",
                "file=/s/emmc.qcow2,format=qcow2,if=none,id=emmc",
            ]
        );
        assert!(a.join(" ").contains("virtio-blk-device,drive=emmc"));
    }

    #[test]
    fn the_install_guest_boots_the_bootstrap_with_its_parameters() {
        let a = install(HVF_GIC);
        let initrd = a.iter().skip_while(|x| *x != "-initrd").nth(1).unwrap();
        assert_eq!(initrd, "/k/bootstrap.cpio.gz");
        let append = a.iter().skip_while(|x| *x != "-append").nth(1).unwrap();
        assert_eq!(
            append,
            "console=ttyAMA0 loglevel=4 panic=5 rdinit=/init cdj3k.serial=0123456789abcdef virtio_blk.emmc_index=1"
        );
        let j = a.join(" ");
        assert!(j.contains("-no-reboot") && j.contains("-nic none"), "{j}");
        assert!(!j.contains("-display") && !j.contains("-audiodev"), "{j}");
    }

    #[test]
    fn nothing_the_player_needs_is_attached() {
        let a = argv(HVF).join(" ");
        assert!(
            a.contains("-nic none"),
            "the default NIC must be refused: {a}"
        );
        for unwanted in ["-display", "-audiodev", "-netdev", "-qmp", "-chardev"] {
            assert!(!a.contains(unwanted), "{unwanted} has no place here: {a}");
        }
    }
}
