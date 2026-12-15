//! The ECW336's NAND layout, read off a live unit's `mtdparts`.
//!
//! 256 MiB Winbond NAND. Two things here differ from the ap-hk07 boards and
//! both have bitten a bench session:
//!
//! - **`0:ETHPHYFW` exists.** It holds the Aquantia 10G PHY's firmware, which
//!   u-boot CRC-checks and loads before the uplink comes up. Lose it and the
//!   unit boots with no uplink at all.
//! - **`0:BOOTCONFIG` / `0:BOOTCONFIG1` do not exist**, and the env partition is
//!   512K at `0x700000` — not the 256K at `0x40000` that reading the images from
//!   a desk suggested.
//!
//! And the trap that makes offsets worse than useless: **the A/B rootfs labels
//! swap with the active slot.** Booted from FW2, u-boot calls `0x87c0000`
//! `rootfs` and `0x1000000` `rootfs_1`. `rootfs` always means "the slot I am
//! running from", so it is never the write target and `rootfs_1` always is.
//! Resolve partitions by **name**, re-read `/proc/mtd` after a slot switch, and
//! never map a name to a remembered offset.

/// One partition as `mtdparts` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    /// Size in bytes.
    pub size: u64,
    /// Absolute offset in bytes.
    pub offset: u64,
    /// Why it matters before a write, if it does.
    pub note: Option<&'static str>,
}

const K: u64 = 1024;
const M: u64 = 1024 * 1024;

/// The layout from a live ECW336 (firmware 1.8.118-12), in flash order.
pub const LAYOUT: &[Part] = &[
    Part { name: "0:SBL1", size: M, offset: 0, note: None },
    Part { name: "0:MIBIB", size: M, offset: 0x100000, note: None },
    Part { name: "0:QSEE", size: 3 * M, offset: 0x200000, note: None },
    Part { name: "0:DEVCFG", size: 512 * K, offset: 0x500000, note: None },
    Part { name: "0:APDP", size: 512 * K, offset: 0x580000, note: None },
    Part { name: "0:RPM", size: 512 * K, offset: 0x600000, note: None },
    Part { name: "0:CDT", size: 512 * K, offset: 0x680000, note: None },
    Part {
        name: "0:APPSBLENV",
        size: 512 * K,
        offset: 0x700000,
        note: Some("the u-boot env — the ONLY copy of this unit's MAC and serial. Back it up first, keep it as a secret."),
    },
    Part { name: "0:APPSBL", size: 6784 * K, offset: 0x780000, note: Some("u-boot itself. Boot-menu option 9 writes this; treat 9 as unreachable.") },
    Part { name: "cert", size: 384 * K, offset: 0xe20000, note: Some("second identity record on the FIT; on a used ECW336 do not assume it is populated.") },
    Part { name: "userconfig", size: 640 * K, offset: 0xe80000, note: None },
    Part { name: "crashdump", size: 384 * K, offset: 0xf20000, note: None },
    Part {
        name: "0:ART",
        size: 512 * K,
        offset: 0xf80000,
        note: Some("RF calibration. On this board u-boot reports the MAC copy here invalid — back it up anyway, never write it."),
    },
    Part { name: "rootfs", size: 113408 * K, offset: 0x1000000, note: Some("SLOT-RELATIVE name: always the slot you booted from, never the write target.") },
    Part { name: "0:WIFIFW", size: 9 * M, offset: 0x7ec0000, note: None },
    Part { name: "rootfs_1", size: 113408 * K, offset: 0x87c0000, note: Some("SLOT-RELATIVE name: always the spare slot, i.e. the write target.") },
    Part { name: "0:WIFIFW_1", size: 9 * M, offset: 0xf680000, note: None },
    Part {
        name: "0:ETHPHYFW",
        size: 512 * K,
        offset: 0xff80000,
        note: Some("Aquantia 10G PHY firmware — ap-hk07 has no such partition. No uplink without it."),
    },
];

/// Partitions to capture before touching anything, in the order they matter.
pub const BACKUP_FIRST: &[&str] = &["0:APPSBLENV", "0:ART", "cert", "0:ETHPHYFW"];

/// Look a partition up by name.
pub fn find(name: &str) -> Option<&'static Part> {
    LAYOUT.iter().find(|p| p.name == name)
}

/// Human-readable size, matching how `mtdparts` prints it.
pub fn human(size: u64) -> String {
    if size.is_multiple_of(M) {
        format!("{}M", size / M)
    } else {
        format!("{}K", size / K)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_ascend_and_never_overlap() {
        let mut prev_end = 0;
        for p in LAYOUT {
            assert!(
                p.offset >= prev_end,
                "{} at {:#x} overlaps the previous partition ending at {:#x}",
                p.name,
                p.offset,
                prev_end
            );
            prev_end = p.offset + p.size;
        }
        // Everything fits inside the 256 MiB device.
        assert!(
            prev_end <= 256 * M,
            "layout runs past the chip: {prev_end:#x}"
        );
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<&str> = LAYOUT.iter().map(|p| p.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len(), "duplicate partition name");
    }

    #[test]
    fn the_ap_hk07_difference_is_present_and_the_bootconfigs_are_not() {
        assert!(find("0:ETHPHYFW").is_some());
        assert!(find("0:BOOTCONFIG").is_none());
        assert!(find("0:BOOTCONFIG1").is_none());
        // The env partition is the 512K one at 0x700000, not 256K at 0x40000.
        let env = find("0:APPSBLENV").unwrap();
        assert_eq!((env.offset, env.size), (0x700000, 512 * 1024));
    }

    #[test]
    fn the_ab_rootfs_pair_is_the_same_size() {
        let a = find("rootfs").unwrap();
        let b = find("rootfs_1").unwrap();
        assert_eq!(a.size, b.size);
        assert!(a.note.unwrap().contains("SLOT-RELATIVE"));
        assert!(b.note.unwrap().contains("SLOT-RELATIVE"));
    }

    #[test]
    fn every_backup_target_exists_and_says_why() {
        for name in BACKUP_FIRST {
            let p = find(name).unwrap_or_else(|| panic!("{name} missing from LAYOUT"));
            assert!(p.note.is_some(), "{name} should explain itself");
        }
    }

    #[test]
    fn sizes_print_the_way_mtdparts_does() {
        assert_eq!(human(1024 * 1024), "1M");
        assert_eq!(human(512 * 1024), "512K");
        // 113408 KiB is 110.75 MiB, so it stays in K like mtdparts prints it.
        assert_eq!(human(113408 * 1024), "113408K");
    }
}
