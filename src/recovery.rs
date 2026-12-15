//! What the bench taught us about getting back out of an ECW336.
//!
//! Three units, u-boot `2016.01-ECW336 V1.0.0` (Jun 2022), firmware `1.6.67-1`
//! … `1.8.118-12`. Printed by `ecw336 recovery` so it is in the terminal where
//! the mistake would be made, not only in a README.
//!
//! Getting a console in the first place — adapter, pinouts, proving the link —
//! lives in [`crate::uart`] and prints as `ecw336 uart`.

use crate::uart::{self, section};

/// Recovery paths, best first.
pub const RECOVERY: &[(&str, &str)] = &[
    (
        "Restore the env from your own capture",
        "`env default -a` is a last resort, not a first move: it resets `ethaddr`, `hw_id`, `sn` \
         and `snextra` to compiled-in defaults, and on this board nothing else holds them. If \
         you must: `env default -a` (RAM only) -> re-enter identity from your backup -> \
         `env save` -> `env load` -> verify -> cold boot (full power removal, not `reset`).",
    ),
    (
        "TFTP a known-good rootfs: boot-menu option `2`",
        "This board really does have a working TFTP recovery path, which the ap-hk07 units never \
         offered — a bad rootfs is recoverable without JTAG. It does not recover the env, and \
         option `9` right next to it writes the bootloader.",
    ),
    (
        "Prove a slot switch before you trust it",
        "`setenv active_fw <n>` alone is RAM-only and a power cycle reverts it; persisting takes \
         `saveenv`. That cuts both ways: you can test which slot boots without committing \
         anything.",
    ),
    (
        "Boot from RAM to test, write NAND only to keep",
        "A `bootm` out of a TFTP'd image is reversible by a power cycle. A `nand write` is not. \
         If the question is \"does this image run on this board\", RAM answers it.",
    ),
];

/// Things that look like hardware faults and are not.
pub const RED_HERRINGS: &[(&str, &str)] = &[
    (
        "Check the clock before blaming identity",
        "A self-hosted controller rejects a check-in whose header timestamp is more than ~900 s \
         stale with a distinct timestamp error — not the 404 an unknown serial gets. An env wipe \
         resets the clock, so this turns up right after the sessions where you least want a red \
         herring.",
    ),
    (
        "Scan for an open BSS after every flash or reset",
        "A factory-default ECW AP brings up the Multi-AP/mesh onboarding temp WDS link as an \
         *unencrypted* BSS (no Privacy bit, no RSN) alongside the secured one, on a hidden SSID \
         — and a hidden SSID is not security. Parse a scan for blocks with no `RSN:`/`WPA:` \
         rather than eyeballing SSID names, and match the unit's own MAC and its \
         locally-administered variants.",
    ),
    (
        "A missing serial device is not always a fault",
        "Before suspecting the adapter, confirm which driver should have claimed it and that \
         nothing else holds the tty. `ecw336 uart` has the checks that tell a wiring fault, a \
         lying capture and a dead board apart.",
    ),
];

/// Render every section as the CLI prints it.
pub fn render() -> String {
    let mut out = String::new();
    out.push_str(&section("Boot menu", uart::MENU));
    out.push_str(&section("If it won't boot", RECOVERY));
    out.push_str(&section("Looks broken, isn't", RED_HERRINGS));
    out.push_str(
        "\nFor the console itself — adapter, pinout, proving the link — see `ecw336 uart`.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_note_has_a_reason_attached() {
        for rows in [RECOVERY, RED_HERRINGS] {
            for (head, body) in rows {
                assert!(!head.is_empty());
                assert!(
                    body.len() > head.len(),
                    "{head}: a heading with no explanation is not a note"
                );
            }
        }
    }

    #[test]
    fn the_two_unreachable_keys_are_named_in_the_output() {
        let out = render();
        assert!(out.contains("`9`"));
        assert!(out.contains("`e`"));
        assert!(out.contains("option `2`"));
    }

    #[test]
    fn the_prompt_is_never_offered_as_a_board_tell() {
        // An earlier revision of this file claimed `IPQ807x# ` identified the
        // ECW336. It does not: the same prompt came out of an EWS377AP-FIT on
        // the same bench. Keep the claim out of the recovery text entirely.
        let out = render();
        assert!(
            !out.contains("IPQ807x"),
            "the prompt is a u-boot trait, not a board id"
        );
        assert!(!out.contains("(IPQ) #"));
    }
}
