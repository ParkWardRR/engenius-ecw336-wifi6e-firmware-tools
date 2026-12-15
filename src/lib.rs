//! # ecw336
//!
//! Firmware and bootloader tooling for the **EnGenius ECW336** — the Wi-Fi 6E
//! cloud AP on Senao's `ap-hk01-c6` board (Qualcomm IPQ8072A, a QCN9074 6 GHz
//! card, an Aquantia 10G PHY).
//!
//! It is the same silicon and the same Senao image container as the `ap-hk07`
//! trio (EWS377AP v3 · EWS377-FIT · ECW230v3), and that resemblance is the trap
//! this crate exists to document: the **board** is not the same, so an image
//! cannot be moved between them by rewriting its SKU gate. Tooling for the
//! ap-hk07 trio lives in
//! [Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools);
//! this crate deliberately offers **no re-head at all**, because on `ap-hk01-c6`
//! there is no sibling SKU to re-head to.
//!
//! Four deterministic jobs:
//! - [`header`] — parse/validate the Senao image header and name the board a
//!   `product_id` belongs to (`291` → ECW336 → `ap-hk01-c6`).
//! - [`serial`] — the **Code27** check-character math for 12-char serials and
//!   the 20-char `snextra`. The ECW336's model code is `E4T`, not an `X4n`.
//! - [`env`] — read a `printenv` capture: completeness, the A/B slot selector,
//!   and whether the unit's identity is actually there. On this board the
//!   u-boot env is the **only** copy of the MAC.
//! - [`mtd`] — the verified 256 MiB NAND layout, including `0:ETHPHYFW`, which
//!   the ap-hk07 boards do not have.
//!
//! Nothing here touches a device, a network or a bootloader. It transforms
//! bytes and strings you hand it and prints what it found. See `SAFETY.md`.
//!
//! **Unofficial / not affiliated with EnGenius or Senao.** For interoperability
//! and self-hosting on hardware you own.

pub mod env;
pub mod header;
pub mod mtd;
pub mod recovery;
pub mod serial;
pub mod uart;
pub mod ubi;

/// Crate-wide error type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Image is shorter than the fields we need to read.
    TooShort { need: usize, got: usize },
    /// Magic value at offset 0x5C was not `0x12345678` (Senao header).
    BadMagic { got: u32 },
    /// A serial/model-code string had the wrong length.
    BadLength {
        field: &'static str,
        want: usize,
        got: usize,
    },
    /// A serial/model-code contained a character outside the allowed set.
    BadChar { field: &'static str },
    /// No UBI erase-counter header magic (`UBI#`) at the start of the image.
    NotUbiImage,
    /// The UBI image parsed, but no volume with the given name was found.
    VolumeNotFound { name: String },
    /// Expected a flattened device tree (FDT) blob but the magic didn't match.
    NotFdt,
    /// A user-supplied header XOR key was malformed or does not decode the image.
    BadKey { reason: String },
    /// The `active_fw` A/B selector is missing or not `0`/`1`, so "the inactive
    /// slot" cannot be named and no write may be planned.
    UnknownSlot { got: String },
    /// The bootloader environment is missing variables the unit needs to boot.
    EnvIncomplete { missing: Vec<&'static str> },
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::TooShort { need, got } => {
                write!(f, "image too short: need {need} bytes, got {got}")
            }
            Error::BadMagic { got } => {
                write!(f, "bad Senao magic: expected 0x12345678, got {got:#010x}")
            }
            Error::BadLength { field, want, got } => {
                write!(f, "{field}: expected {want} chars, got {got}")
            }
            Error::BadChar { field } => write!(f, "{field}: contains a disallowed character"),
            Error::NotUbiImage => write!(f, "not a UBI image: missing 'UBI#' EC header magic"),
            Error::VolumeNotFound { name } => write!(f, "UBI volume not found: {name}"),
            Error::NotFdt => write!(f, "not a flattened device tree: bad or missing magic"),
            Error::BadKey { reason } => write!(f, "header key: {reason}"),
            Error::UnknownSlot { got } => write!(
                f,
                "cannot name the A/B slot: active_fw = {got:?} (expected \"0\" = FW1 or \
                 \"1\" = FW2). app_part is NOT the selector — refusing to guess which slot \
                 is spare"
            ),
            Error::EnvIncomplete { missing } => write!(
                f,
                "bootloader env is incomplete, missing {}: a valid-but-incomplete env is \
                 what bricks this board. Restore your printenv capture before writing \
                 anything",
                missing.join(", ")
            ),
        }
    }
}

impl std::error::Error for Error {}
