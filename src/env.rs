//! The u-boot environment of an ECW336, read from a `printenv` capture.
//!
//! On the ap-hk07 boards the env is one of two identity copies — the `cert`
//! partition holds a second. **On this board it is the only one.** A stock
//! ECW336 boots with `eth0..eth5 MAC Address from ART is not valid` and falls
//! back to the Qualcomm dummy `00:03:7f:ba:db:ad`; the unit's real EnGenius-OUI
//! MAC exists nowhere but env `ethaddr` (the VAP MACs are `ethaddr`+1/+2/+3).
//! The controller pre-shared key is derived from the MAC and the serial, so
//! losing the env is permanent identity loss, not an inconvenience.
//!
//! Everything here is read-only analysis of text you captured. The crate never
//! writes an env; it prints the `fw_setenv` / `setenv` line you would run, and
//! refuses to print one at all when the env it was shown is incomplete.

use std::collections::BTreeMap;

use crate::Error;

/// The A/B selector. `app_part` sits next to it and is **not** the selector.
pub const AB_SLOT_VAR: &str = "active_fw";

/// The Qualcomm placeholder MAC u-boot falls back to when ART is unreadable.
/// Seeing this in `ethaddr` means the real MAC is **not** on the unit.
pub const DUMMY_MAC: &str = "00:03:7f:ba:db:ad";

/// Variables this bootloader generation needs in order to boot.
///
/// `rootfsname` is deliberately absent: the ECW336 and the EWS377-FIT both boot
/// without it, and demanding it would condemn a healthy env.
pub const REQUIRED: &[&str] = &["bootcmd", "active_fw", "app_part", "ethaddr", "machid"];

/// Identity variables. Not required to boot — required to still be *this unit*
/// afterwards.
pub const IDENTITY: &[&str] = &["ethaddr", "sn", "snextra", "hw_id", "hw_ver"];

/// A/B firmware slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// `active_fw=0`
    Fw1,
    /// `active_fw=1`
    Fw2,
}

impl Slot {
    pub fn label(self) -> &'static str {
        match self {
            Slot::Fw1 => "FW1",
            Slot::Fw2 => "FW2",
        }
    }
    pub fn value(self) -> &'static str {
        match self {
            Slot::Fw1 => "0",
            Slot::Fw2 => "1",
        }
    }
    pub fn other(self) -> Slot {
        match self {
            Slot::Fw1 => Slot::Fw2,
            Slot::Fw2 => Slot::Fw1,
        }
    }
}

/// A parsed `printenv` dump.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env(pub BTreeMap<String, String>);

/// Parse `printenv` output: `key=value` per line, `#` comments and blank lines
/// ignored, first `=` splits. A value may itself contain `=` (`bootargs`).
pub fn parse_printenv(text: &str) -> Env {
    let mut m = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if !k.is_empty() {
                m.insert(k.to_string(), v.to_string());
            }
        }
    }
    Env(m)
}

impl Env {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: &str, value: &str) {
        self.0.insert(key.to_string(), value.to_string());
    }

    /// Required variables that are absent or empty.
    pub fn missing(&self) -> Vec<&'static str> {
        REQUIRED
            .iter()
            .copied()
            .filter(|k| self.get(k).unwrap_or("").is_empty())
            .collect()
    }

    /// Identity variables that are absent or empty.
    pub fn missing_identity(&self) -> Vec<&'static str> {
        IDENTITY
            .iter()
            .copied()
            .filter(|k| self.get(k).unwrap_or("").is_empty())
            .collect()
    }

    /// `true` when `ethaddr` is the Qualcomm placeholder rather than a real
    /// EnGenius-OUI MAC — i.e. this capture does **not** contain the unit's
    /// identity, whatever else it has.
    pub fn mac_is_placeholder(&self) -> bool {
        self.get("ethaddr")
            .map(|m| m.eq_ignore_ascii_case(DUMMY_MAC))
            .unwrap_or(false)
    }

    /// A capture so bare it looks like a wiped env rather than a healthy one.
    pub fn looks_wiped(&self) -> bool {
        self.0.len() < REQUIRED.len() || self.missing().len() > 1
    }

    /// The slot the unit booted from, from `active_fw`.
    pub fn active_slot(&self) -> Result<Slot, Error> {
        match self.get(AB_SLOT_VAR) {
            Some("0") => Ok(Slot::Fw1),
            Some("1") => Ok(Slot::Fw2),
            other => Err(Error::UnknownSlot {
                got: other.unwrap_or("<absent>").to_string(),
            }),
        }
    }

    /// The slot a write may target: the one the unit is **not** running from.
    pub fn inactive_slot(&self) -> Result<Slot, Error> {
        Ok(self.active_slot()?.other())
    }

    /// The `fw_setenv` line that would switch slots, or an error when the env is
    /// incomplete or the current slot cannot be named. Append-only: this sets a
    /// field that already exists, it never erases or rebuilds the env.
    pub fn plan_switch_slot(&self) -> Result<String, Error> {
        self.gate()?;
        let target = self.inactive_slot()?;
        Ok(format!("fw_setenv {AB_SLOT_VAR} {}", target.value()))
    }

    /// The u-boot-prompt form of the same write. On this family the bootloader
    /// prompt is usually the only console there is, so both forms matter.
    pub fn plan_set_uboot(&self, key: &str, value: &str) -> Result<String, Error> {
        self.gate()?;
        if key.is_empty() || value.is_empty() {
            // An empty value *deletes* a u-boot variable. Never emit that.
            return Err(Error::EnvIncomplete {
                missing: vec!["a non-empty key and value"],
            });
        }
        Ok(format!("setenv {key} {value} ; saveenv"))
    }

    /// Refuse to plan any write against an env that is missing boot variables.
    fn gate(&self) -> Result<(), Error> {
        let missing = self.missing();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(Error::EnvIncomplete { missing })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/testdata/ecw336-printenv.txt");

    fn fixture() -> Env {
        parse_printenv(FIXTURE)
    }

    #[test]
    fn a_stock_env_is_complete_without_rootfsname() {
        let e = fixture();
        assert!(e.missing().is_empty(), "missing {:?}", e.missing());
        assert!(e.missing_identity().is_empty());
        assert!(!e.looks_wiped());
        // hw_id low half is the product id: 0x0123 = 291.
        assert_eq!(e.get("hw_id"), Some("01010123"));
        assert!(
            e.get("rootfsname").is_none(),
            "this generation boots without it"
        );
    }

    #[test]
    fn slots_are_symmetric_and_app_part_is_not_the_selector() {
        let mut e = fixture();
        assert_eq!(e.active_slot().unwrap(), Slot::Fw1);
        assert_eq!(e.inactive_slot().unwrap(), Slot::Fw2);
        assert_eq!(e.plan_switch_slot().unwrap(), "fw_setenv active_fw 1");
        e.set(AB_SLOT_VAR, "1");
        assert_eq!(e.active_slot().unwrap(), Slot::Fw2);
        assert_eq!(e.plan_switch_slot().unwrap(), "fw_setenv active_fw 0");
        assert!(!e.plan_switch_slot().unwrap().contains("app_part"));
    }

    #[test]
    fn an_unreadable_selector_fails_closed() {
        let mut e = fixture();
        for bad in ["", "2", "FW1", "yes"] {
            e.set(AB_SLOT_VAR, bad);
            assert!(matches!(e.active_slot(), Err(Error::UnknownSlot { .. })));
            assert!(e.plan_switch_slot().is_err(), "active_fw={bad:?}");
        }
        e.0.remove(AB_SLOT_VAR);
        assert!(matches!(e.active_slot(), Err(Error::UnknownSlot { .. })));
    }

    #[test]
    fn no_write_is_planned_against_an_incomplete_env() {
        let broken = parse_printenv("ethaddr=00:03:7f:ba:db:ad\nactive_fw=0\n");
        assert!(matches!(
            broken.plan_switch_slot(),
            Err(Error::EnvIncomplete { .. })
        ));
        assert!(matches!(
            broken.plan_set_uboot("cloud_id", "3"),
            Err(Error::EnvIncomplete { .. })
        ));
        assert!(broken.looks_wiped());
    }

    #[test]
    fn an_empty_value_is_refused_because_it_deletes_the_variable() {
        let e = fixture();
        assert!(e.plan_set_uboot("cloud_id", "").is_err());
        assert!(e.plan_set_uboot("", "3").is_err());
        assert_eq!(
            e.plan_set_uboot("cloud_id", "3").unwrap(),
            "setenv cloud_id 3 ; saveenv"
        );
    }

    #[test]
    fn the_placeholder_mac_is_called_out() {
        let e = fixture();
        // The published fixture carries the dummy on purpose.
        assert!(e.mac_is_placeholder());
        let mut real = e.clone();
        real.set("ethaddr", "88:dc:96:00:00:01");
        assert!(!real.mac_is_placeholder());
    }

    #[test]
    fn values_containing_equals_survive_parsing() {
        let e = parse_printenv("bootargs=ubi.mtd=rootfs root=mtd:ubi_rootfs\n");
        assert_eq!(
            e.get("bootargs"),
            Some("ubi.mtd=rootfs root=mtd:ubi_rootfs")
        );
    }
}
