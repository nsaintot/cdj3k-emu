//! The provisioning pipeline that a run follows on its worker thread. It
//! reports its stage and its log to the window that watches it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::Context;

use cdj3k_emu_firmware::{Install, InstallError, LuksKey};
use cdj3k_emu_panel::Model;
use cdj3k_emu_storage::StagedFirmware;

#[derive(Clone, Debug)]
pub(super) enum ProvisionStep {
    CreatingEmmc,
    Installing,
    PatchingInitramfs,
    Done,
    Error(String),
}

/// The stages a run goes through, in the order the meter draws them.
pub(super) const STAGES: [&str; 3] = ["Create eMMC image", "Install firmware", "Patch initramfs"];

impl ProvisionStep {
    pub(super) fn label(&self) -> &str {
        match self {
            Self::CreatingEmmc => "Creating eMMC image…",
            Self::Installing => "Installing firmware…",
            Self::PatchingInitramfs => "Patching initramfs…",
            Self::Done => "Done",
            Self::Error(_) => "Error",
        }
    }

    /// Which of [`STAGES`] the run is on, if it is still on one.
    pub(super) fn stage(&self) -> Option<usize> {
        match self {
            Self::CreatingEmmc => Some(0),
            Self::Installing => Some(1),
            Self::PatchingInitramfs => Some(2),
            Self::Done | Self::Error(_) => None,
        }
    }

    pub(super) fn is_terminal(&self) -> bool {
        matches!(self, Self::Done | Self::Error(_))
    }
}

/// Why an update file cannot go in a slot being set up as `model`, if it
/// cannot.
///
/// A `.UPD` is a bare LUKS container whose header names no product, so only
/// its file name identifies the deck: a CDJ-3000 slot takes a `CDJ3K…`, an
/// XDJ-AZ slot an `XDJAZ…` or `EP147…`, and any other name is refused.
pub(super) fn upd_name_objection(path: &str, model: Model, slot: u32) -> Option<String> {
    match Model::from_firmware_file_name(path) {
        Some(named) if named == model => None,
        Some(named) => Some(format!(
            "This is a {named} update. Slot {slot} is being set up as a {model}."
        )),
        None => Some(format!(
            "This is not a {model} update. Its name should be {}, as Pioneer publishes it.",
            name_list(model)
        )),
    }
}

/// The names a deck's update file can have, such as "CDJ1500X… or EP166…".
fn name_list(model: Model) -> String {
    let names: Vec<String> = model
        .firmware_file_names()
        .iter()
        .map(|n| format!("{n}…"))
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

fn bundled_resources() -> std::path::PathBuf {
    cdj3k_emu_platform::bundled::resources()
}

/// One line of a run's log, formatted in place.
macro_rules! log {
    ($run:expr, $($arg:tt)*) => {
        $run.log(&format!($($arg)*))
    };
}

/// Where a run reports its stage and its log, and the window to repaint when
/// either changes.
struct Run {
    status: Arc<Mutex<ProvisionStep>>,
    log: Arc<Mutex<String>>,
    ctx: Context,
}

/// The run has stopped; its status says why.
struct Stopped;

impl Run {
    fn set(&self, step: ProvisionStep) {
        *self.status.lock().unwrap() = step;
        self.ctx.request_repaint();
    }

    fn log(&self, line: &str) {
        eprintln!("cdj3k-emu-provision: {line}");
        {
            let mut g = self.log.lock().unwrap();
            g.push_str(line);
            g.push('\n');
        }
        self.ctx.request_repaint();
    }

    /// Returns the step's value. On an error, logs the error and stops the run.
    fn check<T, E: ToString>(&self, result: Result<T, E>) -> Result<T, Stopped> {
        result.map_err(|e| {
            log!(self, "[error] {}", e.to_string());
            self.set(ProvisionStep::Error(
                "Provisioning failed. See the console for details.".to_string(),
            ));
            Stopped
        })
    }
}

/// What a run installs, and where.
struct Job {
    upd_path: PathBuf,
    key: Option<LuksKey>,
    instance: u32,
    model: Model,
    ssh: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn provision(
    upd_path: PathBuf,
    key: Option<LuksKey>,
    target_instance: u32,
    model: Model,
    ssh: bool,
    status: Arc<Mutex<ProvisionStep>>,
    log: Arc<Mutex<String>>,
    ctx: Context,
) {
    let run = Run { status, log, ctx };
    let job = Job {
        upd_path,
        key,
        instance: target_instance,
        model,
        ssh,
    };
    if install(&job, &run).is_ok() {
        log!(run, "[done] All steps completed.");
        run.set(ProvisionStep::Done);
    }
}

fn install(job: &Job, run: &Run) -> Result<(), Stopped> {
    log!(
        run,
        "[slot] Installing into instance-{} ({}).",
        job.instance,
        job.model
    );
    let staged = run.check(StagedFirmware::new(job.instance))?;
    let paths = staged.paths.clone();
    let out_dir = paths.dir().to_path_buf();
    run.check(std::fs::create_dir_all(&out_dir))?;
    log!(
        run,
        "[slot] The staging directory is {}.",
        out_dir.display()
    );

    // An `.iso` is already decrypted, so its name is not checked.
    if job.key.is_some() {
        check_name(job, run)?;
    }
    // The emulator's kernel and the install guest ship in the app bundle.
    let resources_dir = bundled_resources();
    let kernel = resources_dir.join("Image");
    let serial = soc_serial(run)?;
    log!(run, "[serial] The SoC serial is {}.", serial);

    // 1. A blank eMMC, as a deck leaves the factory.
    run.set(ProvisionStep::CreatingEmmc);
    create_emmc(job, paths.emmc.clone(), run)?;

    // 2. The firmware's own updater installs the update on it. The install
    //    guest hands back the kernel it installed, which carries the Pioneer
    //    initramfs: the base of the rootfs, with the app and its libraries.
    run.set(ProvisionStep::Installing);
    let initramfs_orig = out_dir.join("initramfs-orig.cpio");
    let bootstrap = resources_dir.join(cdj3k_emu_firmware::install::BOOTSTRAP);
    let release = install_firmware(
        job,
        &kernel,
        &bootstrap,
        &paths.emmc,
        &serial,
        &initramfs_orig,
        &out_dir,
        run,
    )?;

    // 3. Patch the initramfs and install the emulator's kernel.
    run.set(ProvisionStep::PatchingInitramfs);
    log!(
        run,
        "[patch] The resources directory is {}.",
        resources_dir.display()
    );
    install_kernel(&kernel, &paths.kernel, run)?;
    let patch = Patch {
        orig: &initramfs_orig,
        resources: &resources_dir,
        kernel: &kernel,
        out: &paths.initramfs,
    };
    patch_initramfs(&patch, job.ssh, run)?;
    log!(run, "[patch] Wrote {}.", paths.initramfs.display());
    let _ = std::fs::remove_file(&initramfs_orig);

    // 4. Record the staged installation as complete, so the window that owns
    //    the slot can swap it in.
    if let Some(prev) = cdj3k_emu_storage::InstanceSettings::saved_model(job.instance) {
        if prev != job.model {
            log!(
                run,
                "[slot] Once applied, this install replaces the {prev} installation."
            );
        }
    }
    run.check(staged.finish(job.model, release.as_deref(), &serial))
}

/// Refuse a `.UPD` whose name is not one of the model's.
fn check_name(job: &Job, run: &Run) -> Result<(), Stopped> {
    let name = job.upd_path.to_string_lossy();
    match upd_name_objection(&name, job.model, job.instance) {
        Some(objection) => {
            log!(run, "[deck] {objection}");
            run.set(ProvisionStep::Error(objection));
            Err(Stopped)
        }
        None => {
            log!(run, "[deck] The file is named as a {} update.", job.model);
            Ok(())
        }
    }
}

/// Runs the install guest. Returns the release the package names.
fn install_firmware(
    job: &Job,
    kernel: &Path,
    bootstrap: &Path,
    emmc: &Path,
    serial: &str,
    initramfs_out: &Path,
    work_dir: &Path,
    run: &Run,
) -> Result<Option<String>, Stopped> {
    log!(
        run,
        "[install] Running the firmware's updater on {}.",
        job.upd_path.display()
    );
    let runner = cdj3k_emu_runtime::QemuGuestRunner::default();
    let result = cdj3k_emu_firmware::install(
        &Install {
            update: &job.upd_path,
            key: job.key.as_ref(),
            emmc,
            emmc_index: job.model.spec().emmc_index,
            serial,
            kernel,
            bootstrap,
            work_dir,
            runner: &runner,
        },
        initramfs_out,
        &|line| log!(run, "[install] {line}"),
    );
    if let Err(InstallError::NoKey) = result {
        let message = "The key does not open this update file.".to_string();
        log!(run, "[install] {message}");
        run.set(ProvisionStep::Error(message));
        return Err(Stopped);
    }
    let installed = run.check(result)?;
    log!(
        run,
        "[install] Installed release {}.",
        installed.release.as_deref().unwrap_or("(unknown)")
    );
    Ok(installed.release)
}

fn install_kernel(kernel_src: &Path, kernel_out: &Path, run: &Run) -> Result<(), Stopped> {
    log!(
        run,
        "[kernel] Copying the kernel {} to {}.",
        kernel_src.display(),
        kernel_out.display()
    );
    run.check(
        std::fs::copy(kernel_src, kernel_out)
            .map(|_| ())
            .map_err(|e| std::io::Error::other(format!("could not copy Image: {e}"))),
    )?;
    log!(run, "[kernel] Installed the kernel.");
    Ok(())
}

/// The files an initramfs patch reads and writes.
struct Patch<'a> {
    orig: &'a Path,
    resources: &'a Path,
    /// The kernel the provisioning guest boots.
    kernel: &'a Path,
    out: &'a Path,
}

/// Patching happens inside a throwaway guest, where the scripts' modes,
/// symlinks and setuid bits hold. Setting `CDJ3K_INITRAMFS_HOST` patches on
/// the host instead, which needs bash, GNU sed and cpio and drops setuid.
fn patch_initramfs(patch: &Patch<'_>, ssh: bool, run: &Run) -> Result<(), Stopped> {
    if std::env::var_os("CDJ3K_INITRAMFS_HOST").is_some() {
        run.check(
            cdj3k_emu_firmware::patch_initramfs(patch.orig, patch.resources, patch.out)
                .map_err(|e| std::io::Error::other(e.to_string())),
        )?;
        return Ok(());
    }
    let scratch = patch.out.with_extension("handback.img");
    let size = run.check(
        cdj3k_emu_firmware::initramfs_guest::scratch_size_for(patch.orig)
            .map_err(|e| std::io::Error::other(e.to_string())),
    )?;
    run.check(std::fs::File::create(&scratch).and_then(|f| f.set_len(size)))?;
    log!(
        run,
        "[patch] The provisioning guest gets {} MiB of scratch space.",
        size / (1 << 20)
    );

    let runner = cdj3k_emu_runtime::QemuGuestRunner {
        ssh,
        ..Default::default()
    };
    if ssh {
        log!(run, "[patch] Root SSH is enabled.");
    }
    let result = cdj3k_emu_firmware::patch_initramfs_in_guest(
        patch.orig,
        patch.resources,
        patch.out,
        &cdj3k_emu_firmware::GuestProvision {
            kernel: patch.kernel,
            scratch: &scratch,
            runner: &runner,
        },
    );
    let _ = std::fs::remove_file(&scratch);
    run.check(result.map_err(|e| std::io::Error::other(e.to_string())))?;
    Ok(())
}

/// Returns the SoC serial for the new installation. The guest reports it in
/// `/proc/cpuinfo`, and `genkey_pr` hashes it into the cabinet passphrase, so
/// the install guest and every later boot use the same serial.
/// `CDJ3K_SOC_SERIAL` pins the serial of a particular deck.
fn soc_serial(run: &Run) -> Result<String, Stopped> {
    match std::env::var("CDJ3K_SOC_SERIAL") {
        Ok(pinned) => run.check(cdj3k_emu_storage::InstanceSettings::parse_soc_serial(
            &pinned,
        )),
        Err(_) => Ok(cdj3k_emu_storage::InstanceSettings::mint_soc_serial()),
    }
}

fn create_emmc(job: &Job, path: PathBuf, run: &Run) -> Result<(), Stopped> {
    log!(run, "[emmc] Creating {}.", path.display());
    let cfg = cdj3k_emu_storage::EmmcConfig {
        path,
        instance_id: job.instance,
        model: job.model,
    };
    run.check(cdj3k_emu_storage::provision_emmc(&cfg))?;
    log!(run, "[emmc] Created a blank eMMC.");
    Ok(())
}
