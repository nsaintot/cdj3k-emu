//! eMMC qcow2 provisioning.
//!
//! Creates a 29.1 GB sparse qcow2 image with the GPT partition layout of the
//! deck's eMMC, and the U-Boot environment its `fw_env.config` points at
//! (offset 0x3f8000).  The guest kernel names the disk after the deck's own
//! eMMC: `mmcblk1` on the CDJ-3000, CDJ-3000X and XDJ-AZ, `mmcblk0` on the
//! CDJ-1500X.
//!
//! CDJ-3000 / CDJ-3000X / XDJ-AZ (RK3399):
//!   p1  4 MB    raw   Bootloader (LOADER) - zeroed; holds the U-Boot env
//!   p2  4 MB    raw   TrustFirmware (BL3X) - zeroed
//!   p3  4 MB    raw   Rockchip resource (RSCE) - zeroed
//!   p4  128 MB  raw   Recovery firmware slot - holds the staged cabinet.img
//!   p5  256 MB  raw   App firmware slot A - zeroed
//!   p6  256 MB  raw   App firmware slot B - zeroed
//!   p7  64 MB   ext4  Settings (/home/root/settings)
//!   p8  rest    ext4  User data / rekordbox cache (/mnt)
//!
//! CDJ-1500X (RK3566), as its emmc-fs.sh lists them:
//!   p1  4 MB    raw   U-Boot - zeroed; holds the U-Boot env
//!   p2  256 MB  raw   Boot slot A - zeroed
//!   p3  256 MB  raw   Boot slot B - holds the staged cabinet.img
//!   p4  64 MB   ext4  Settings (/home/root/settings)
//!   p5  512 MB  ext4  Update (/home/root/update)
//!   p6  rest    ext4  Work (/mnt)
//!
//! The ext4 partitions are left unformatted; the guest's emmc-fs.sh formats
//! them on first boot.  The emulator boots its kernel from `-kernel`.

use std::collections::BTreeMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crc::{Crc, CRC_32_ISO_HDLC};

use cdj3k_emu_panel::Model;

use crate::gpt::{linux_data_type, write_gpt, PartEntry};

pub use cdj3k_emu_firmware::FirmwareInfo;

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;
const SECTOR: u64 = 512;

/// Total virtual disk size: 31,243,370,496 bytes, about 29.1 GiB.
pub const EMMC_SIZE: u64 = 29 * GB + 100 * MB;

/// fw_env.config: /dev/mmcblk<emmc_index>  0x003f8000  0x8000
const UBOOT_ENV_OFFSET: u64 = 0x003f8000;
const UBOOT_ENV_SIZE: usize = 0x8000;

/// Configuration for eMMC image creation.
pub struct EmmcConfig {
    /// Output path for the qcow2 image.
    pub path: PathBuf,
    /// The slot number, from which the serial number is derived.
    pub instance_id: u32,
    /// The deck this image is for.  Selects the `model` U-Boot variable, which
    /// `genkey_pr` hashes with the SoC serial into the cabinet.img passphrase.
    pub model: Model,
    /// Version metadata from the firmware ISO.
    pub firmware: FirmwareInfo,
    /// The firmware's `images/cabinet.img`, written raw into a partition that
    /// nothing boots from, so that the guest can install it on its first boot.
    /// `None` stages nothing, and the deck runs without Widevine or Device
    /// Library Plus.
    pub cabinet: Option<Vec<u8>>,
}

impl EmmcConfig {
    pub fn new(path: PathBuf, instance_id: u32) -> Self {
        Self {
            path,
            instance_id,
            model: Model::Cdj3k,
            firmware: FirmwareInfo::default(),
            cabinet: None,
        }
    }
}

/// The eMMC image of slot `instance_id`: `instance-N/emmc.qcow2` in the
/// per-user data directory.
pub fn default_path(instance_id: u32) -> PathBuf {
    crate::FirmwarePaths::new(instance_id).emmc
}

/// Ensure the eMMC qcow2 exists, creating and partitioning it if not.
/// Returns the path to the image.
pub fn provision_emmc(config: &EmmcConfig) -> std::io::Result<&Path> {
    if config.path.exists() {
        return Ok(&config.path);
    }
    if let Some(parent) = config.path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Step 1: create a sparse raw file, write the GPT, and inject the U-Boot env.
    let raw_path = config.path.with_extension("raw.tmp");
    write_gpt_raw(&raw_path, config)?;

    // Step 2: convert to qcow2. [`cdj3k_emu_platform::bundled::tool`] finds
    // `qemu-img`, preferring the copy bundled next to the running executable,
    // so a packaged build does not depend on the user's `PATH`.
    convert_to_qcow2(&raw_path, &config.path)?;
    std::fs::remove_file(&raw_path)?;

    Ok(&config.path)
}

/// The U-Boot environment a slot's eMMC carries, as key/value pairs.
///
/// Returns `None` when the block is not mapped in the image or its CRC does
/// not match the data after it, as in a half-written or foreign image.
pub fn read_uboot_env(emmc: &Path) -> Option<BTreeMap<String, String>> {
    let block = crate::qcow2::read_at(emmc, UBOOT_ENV_OFFSET, UBOOT_ENV_SIZE).ok()??;
    let (stored, data) = block.split_at(4);
    let stored = u32::from_le_bytes(stored.try_into().expect("4 bytes"));
    if Crc::<u32>::new(&CRC_32_ISO_HDLC).checksum(data) != stored {
        return None;
    }
    let mut env = BTreeMap::new();
    for entry in data.split(|b| *b == 0) {
        // The list ends at the first empty entry: its double-null terminator.
        if entry.is_empty() {
            break;
        }
        if let Some((k, v)) = String::from_utf8_lossy(entry).split_once('=') {
            env.insert(k.to_string(), v.to_string());
        }
    }
    Some(env)
}

/// Build and write a valid U-Boot environment block at UBOOT_ENV_OFFSET.
///
/// Format: [CRC32-LE 4 bytes][key=value\0 ... \0\0][zero padding to UBOOT_ENV_SIZE]
/// CRC32 covers bytes [4..UBOOT_ENV_SIZE] (the env data region).
fn write_uboot_env(
    file: &mut std::fs::File,
    instance_id: u32,
    model: Model,
    fw: &FirmwareInfo,
) -> std::io::Result<()> {
    let serial = cdj3k_emu_platform::identity::device_serial(instance_id);

    let vars = uboot_vars(model, fw, &serial);

    // Write each "key=value" pair with a null terminator, then a final null.
    let mut env_data = Vec::with_capacity(UBOOT_ENV_SIZE - 4);
    for (k, v) in &vars {
        env_data.extend_from_slice(k.as_bytes());
        env_data.push(b'=');
        env_data.extend_from_slice(v.as_bytes());
        env_data.push(0);
    }
    env_data.push(0); // double-null terminator

    let data_len = UBOOT_ENV_SIZE - 4;
    assert!(
        env_data.len() <= data_len,
        "the U-Boot environment variables exceed the block size"
    );
    env_data.resize(data_len, 0);

    let crc = Crc::<u32>::new(&CRC_32_ISO_HDLC).checksum(&env_data);

    file.seek(SeekFrom::Start(UBOOT_ENV_OFFSET))?;
    file.write_all(&crc.to_le_bytes())?;
    file.write_all(&env_data)?;

    Ok(())
}

/// The variables a deck's U-Boot environment holds; `serial_number` is this
/// slot's serial.
fn uboot_vars<'a>(model: Model, fw: &'a FirmwareInfo, serial: &'a str) -> Vec<(&'a str, &'a str)> {
    let spec = model.spec();
    let mut vars: Vec<(&str, &str)> = match model {
        // The CDJ-1500X environment has no release or revision variables.
        Model::Cdj1500x => vec![
            ("arch", "arm"),
            ("baudrate", "1500000"),
            ("board", "evb_rk3568"),
            ("board_name", "evb_rk3568"),
            ("bootcmd", "boot_fit"),
            ("bootcmd_emmc", "boot_fit"),
            ("bootdelay", "0"),
            ("cpu", "armv8"),
            ("devnum", "0"),
            ("devtype", "mmc"),
            ("fdt_addr_r", "0x0a100000"),
            ("kernel_addr_no_low_bl32_r", "0x00280000"),
            ("kernel_addr_r", "0x00a80000"),
            ("kernel_bank", "A"),
            ("model", spec.model_env),
            ("model_name", spec.title),
            ("ramdisk_addr_r", "0x0a200000"),
            ("soc", "rockchip"),
            ("stderr", "serial,vidconsole"),
            ("stdin", "serial,usbkbd"),
            ("stdout", "serial,vidconsole"),
            ("vendor", "rockchip"),
        ],
        Model::Cdj3k | Model::Cdj3kx | Model::XdjAz => vec![
            ("arch", "arm"),
            ("baudrate", "115200"),
            ("board", "evb_rk3399"),
            ("board_name", "evb_rk3399"),
            ("bootargs_emmc", "earlycon=uart8250,mmio32,0xff1a0000 swiotlb=1 console=ttyFIQ0 rw rootfstype=ramfs rootwait quiet loglevel=3 coherent_pool=1m"),
            ("bootcmd", "run bootcmd_emmc"),
            ("bootcmd_emmc", "setenv bootargs ${bootargs_emmc};load mmc ${part} ${kernel_addr_r} /${image};run booti_cmd"),
            ("bootdelay", "0"),
            ("booti_cmd", "booti ${kernel_addr_r} - ${fdt_addr_r}"),
            ("boot_type", "normal"),
            ("cpu", "armv8"),
            ("fdt_addr_r", "0x00280000"),
            ("image", "Image"),
            ("kernel_addr_r", "0x10480000"),
            ("kernel_bank", "B"),
            ("miniloader", fw.miniloader.as_deref().unwrap_or("")),
            ("model", spec.model_env),
            ("part", "0:6"),
            ("pxefile_addr_r", "0x00600000"),
            ("ramdisk_addr_r", "0x0a200000"),
            ("release", fw.release.as_deref().unwrap_or("")),
            ("rev_apl", fw.rev_apl.as_deref().unwrap_or("")),
            ("soc", "rockchip"),
            ("stderr", "serial,vidconsole"),
            ("stdout", "serial,vidconsole"),
            ("update_status", "success"),
            ("vendor", "rockchip"),
        ],
    };
    if let Some(rev) = spec.system_rev_env {
        vars.push((rev, fw.rev_system.as_deref().unwrap_or("")));
    }
    vars.push(("serial_number", serial));
    vars
}

/// A deck's eMMC partitions, in order: their sizes and GPT names. The last
/// one takes the rest of the disk.
struct Layout {
    sized: &'static [(u64, &'static str)],
    rest: &'static str,
    /// The partition the cabinet image is staged in, from 0.
    stage: usize,
}

fn layout(model: Model) -> Layout {
    match model {
        Model::Cdj1500x => Layout {
            sized: &[
                (4 * MB, "uboot"),
                (256 * MB, "boota"),
                (256 * MB, "bootb"),
                (64 * MB, "setting"),
                (512 * MB, "update"),
            ],
            rest: "reserve",
            stage: 2,
        },
        Model::Cdj3k | Model::Cdj3kx | Model::XdjAz => Layout {
            sized: &[
                (4 * MB, "bootloader"),
                (4 * MB, "trustfirmware"),
                (4 * MB, "resource"),
                (128 * MB, "recovery"),
                (256 * MB, "firmware-a"),
                (256 * MB, "firmware-b"),
                (64 * MB, "settings"),
            ],
            rest: "userdata",
            stage: 3,
        },
    }
}

fn sectors(bytes: u64) -> u64 {
    bytes.div_ceil(SECTOR)
}

/// The first line of the 512-byte ASCII header at the start of the staging
/// partition. The header carries the image length, and the cabinet image
/// follows it. Guest patch 14 reads both.
const CABINET_STAGE_MAGIC: &str = "CDJ3KCAB1";
const CABINET_STAGE_HEADER: u64 = 512;

/// Write `cabinet` into `part`, behind the ASCII header the guest parses.
fn stage_cabinet(
    file: &mut std::fs::File,
    part: &PartEntry,
    cabinet: &[u8],
) -> std::io::Result<()> {
    let capacity = (part.last_lba - part.first_lba + 1) * SECTOR;
    let needed = CABINET_STAGE_HEADER + cabinet.len() as u64;
    if needed > capacity {
        return Err(std::io::Error::other(format!(
            "cabinet.img ({} B) exceeds the {} partition ({} B)",
            cabinet.len(),
            part.name,
            capacity
        )));
    }

    let mut header = format!("{}\nsize={}\n", CABINET_STAGE_MAGIC, cabinet.len()).into_bytes();
    header.resize(CABINET_STAGE_HEADER as usize, 0);

    file.seek(SeekFrom::Start(part.first_lba * SECTOR))?;
    file.write_all(&header)?;
    file.write_all(cabinet)
}

fn write_gpt_raw(raw_path: &Path, config: &EmmcConfig) -> std::io::Result<()> {
    // Create a sparse file at the full virtual size; only the GPT, the staged
    // cabinet and the U-Boot env are written.
    cdj3k_emu_platform::sparse_file::create(raw_path, EMMC_SIZE)?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(raw_path)?;

    let disk_sectors = EMMC_SIZE / SECTOR;
    let data = linux_data_type();

    // Partitions start on 1 MiB boundaries. The first usable LBA is 34, after
    // the GPT, and the first partition starts at LBA 2048 (1 MiB).
    let align = 2048u64; // 1 MiB in 512-byte sectors
    let mut cursor = align;

    let mut p = |size_bytes: u64, name: &'static str| -> PartEntry {
        let n_sectors = sectors(size_bytes);
        let first = cursor;
        let last = first + n_sectors - 1;
        cursor = last + 1;
        // Round the next start up to a 1 MiB boundary.
        if !cursor.is_multiple_of(align) {
            cursor = (cursor / align + 1) * align;
        }
        PartEntry::new(data, first, last, name)
    };

    let layout = layout(config.model);
    let mut partitions: Vec<PartEntry> = layout
        .sized
        .iter()
        .map(|&(size, name)| p(size, name))
        .collect();
    // The last partition: the rest of the disk, leaving room for the backup
    // GPT header and entry table.
    let last = disk_sectors - crate::gpt::GPT_BACKUP_RESERVED_SECTORS - 1;
    partitions.push(PartEntry::new(data, cursor, last, layout.rest));

    let mut w = std::io::BufWriter::new(file);
    write_gpt(&mut w, disk_sectors, &partitions)?;
    w.flush()?;

    let mut file = w.into_inner().map_err(|e| e.into_error())?;
    // The kernel boots from `-kernel`; the staged partition is the guest's
    // install source.
    if let Some(cabinet) = &config.cabinet {
        stage_cabinet(&mut file, &partitions[layout.stage], cabinet)?;
    }
    write_uboot_env(
        &mut file,
        config.instance_id,
        config.model,
        &config.firmware,
    )
}

fn convert_to_qcow2(raw: &Path, out: &Path) -> std::io::Result<()> {
    let status = cdj3k_emu_platform::child::command(cdj3k_emu_platform::bundled::tool("qemu-img"))
        .args([
            "convert",
            "-f",
            "raw",
            "-O",
            "qcow2",
            "-o",
            "preallocation=off",
            &raw.to_string_lossy(),
            &out.to_string_lossy(),
        ])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("qemu-img convert failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each deck gets the partitions its own scripts mount. The CDJ-1500X
    /// keeps its settings on p4 and stages the cabinet on p3. The RK3399 decks
    /// keep their settings on p7 and stage the cabinet on p4, the recovery
    /// partition.
    #[test]
    fn each_deck_gets_the_partitions_its_scripts_mount() {
        let l = layout(Model::Cdj1500x);
        let names: Vec<&str> = l.sized.iter().map(|(_, n)| *n).collect();
        assert_eq!(names, ["uboot", "boota", "bootb", "setting", "update"]);
        assert_eq!(l.rest, "reserve");
        assert_eq!(l.sized[l.stage].1, "bootb");
        assert_eq!(l.sized[3].0, 64 * MB);

        for model in [Model::Cdj3k, Model::Cdj3kx, Model::XdjAz] {
            let l = layout(model);
            assert_eq!(l.sized.len(), 7);
            assert_eq!(l.sized[l.stage].1, "recovery");
            assert_eq!(l.sized[6].1, "settings");
        }
    }

    /// The CDJ-1500X environment carries its product UUID, no release or
    /// revision, and the slot's own serial.
    #[test]
    fn the_uboot_env_follows_the_deck() {
        let fw = FirmwareInfo {
            release: Some("1.10".into()),
            rev_system: Some("1.10".into()),
            ..Default::default()
        };
        let vars = uboot_vars(Model::Cdj1500x, &fw, "SERIAL");
        let get = |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
        assert_eq!(get("model"), Some(Model::Cdj1500x.spec().model_env));
        assert_eq!(get("model_name"), Some("CDJ-1500X"));
        assert_eq!(get("board"), Some("evb_rk3568"));
        assert_eq!(get("serial_number"), Some("SERIAL"));
        assert_eq!(get("release"), None);
        assert!(vars.iter().all(|(n, _)| !n.starts_with("rev_")));

        let vars = uboot_vars(Model::Cdj3kx, &fw, "SERIAL");
        let get = |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
        assert_eq!(get("model"), Some("CDJ3000X"));
        assert_eq!(get("release"), Some("1.10"));
        assert_eq!(get("rev_system"), Some("1.10"));
        assert_eq!(get("serial_number"), Some("SERIAL"));

        let vars = uboot_vars(Model::XdjAz, &fw, "SERIAL");
        let get = |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
        assert_eq!(get("model"), Some("XDJAZ"));
        assert_eq!(get("board"), Some("evb_rk3399"));
        assert_eq!(get("part"), Some("0:6"));
        assert_eq!(get("rev_system"), Some("1.10"));
        assert_eq!(get("rev_kernel"), None);
    }

    /// `stage_cabinet` writes the ASCII header guest patch 14 parses, then the
    /// image, and refuses one the partition cannot hold rather than truncating.
    #[test]
    fn stages_the_cabinet_behind_its_header() {
        let dir = std::env::temp_dir().join(format!("cdj3k-cabinet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("emmc.raw");

        let first_lba = 26_624; // p4 in the layout above
        let part = PartEntry::new(linux_data_type(), first_lba, first_lba + 2048, "recovery");
        let cabinet: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();

        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        stage_cabinet(&mut file, &part, &cabinet).unwrap();

        let raw = std::fs::read(&path).unwrap();
        let base = (first_lba * SECTOR) as usize;
        let header = &raw[base..base + CABINET_STAGE_HEADER as usize];
        let end = header.iter().position(|b| *b == 0).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&header[..end]),
            format!("{CABINET_STAGE_MAGIC}\nsize=4096\n")
        );
        assert_eq!(&raw[base + CABINET_STAGE_HEADER as usize..], &cabinet[..]);

        // One sector past the partition is an error, and writes nothing.
        let huge = vec![0u8; (2049 * SECTOR) as usize];
        assert!(stage_cabinet(&mut file, &part, &huge).is_err());
        assert_eq!(std::fs::read(&path).unwrap().len(), raw.len());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
