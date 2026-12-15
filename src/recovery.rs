//! What the bench taught us about getting into, and back out of, an ECW336.
//!
//! Three units, u-boot `2016.01-ECW336 V1.0.0` (Jun 2022), firmware `1.6.67-1`
//! … `1.8.118-12`. Printed by `ecw336 recovery` so it is in the terminal where
//! the mistake would be made, not only in a README.

/// Console and boot-menu facts. One line each: what it is, then why you care.
pub const CONSOLE: &[(&str, &str)] = &[
    (
        "The prompt is `IPQ807x# `, not the ap-hk07 `(IPQ) #`",
        "A bare CR returns exactly \"\\r\\r\\n\\rIPQ807x# \". Any expect pattern, marker regex or \
         script matching on `(IPQ)` silently never fires on this unit — that one difference \
         costs a whole session if you don't know it. The prompt does not identify the board \
         either; read the DTB's `compatible`.",
    ),
    (
        "Press `4` then CR for the CLI",
        "The countdown is about 2 s and a bare `4` with no CR does not select the item.",
    ),
    (
        "`9` and `e` sit on that same menu",
        "`9` TFTP-writes the *bootloader*; `e` erases the env, which on this model is permanent \
         identity loss. Treat both as unreachable keys rather than as things to be careful \
         around.",
    ),
    (
        "115200 8N1 on `ttyMSM0` / `serial@78B3000`",
        "GND to GND, RX to TX, TX to RX — and do not wire VCC on a PoE-powered unit.",
    ),
    (
        "The console pin order is per-board, and the ECW336's is mirrored relative to the FIT's",
        "Moving a harness between boards without re-reading the silkscreen is how you feed 3.3 V \
         into a UART pin. Check the order every time you change model.",
    ),
    (
        "Run exactly one reader on the tty",
        "Two readers split the byte stream and neither copy is a valid log — and it *looks* like \
         a loose wire: captures come back ~25 % complete with 16-24 byte dropouts while the \
         printable-byte ratio still reads 100 %, because dropped bytes vanish rather than \
         corrupt. `lsof` misses the character device; enumerate real FD holders through \
         /proc/*/fd.",
    ),
];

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
         nothing else holds the tty.",
    ),
];

/// Render every section as the CLI prints it.
pub fn render() -> String {
    let mut out = String::new();
    for (title, rows) in [
        ("Console and boot menu", CONSOLE),
        ("If it won't boot", RECOVERY),
        ("Looks broken, isn't", RED_HERRINGS),
    ] {
        out.push_str(&format!("\n{title}\n{}\n", "-".repeat(title.len())));
        for (head, body) in rows {
            out.push_str(&format!("\n* {head}\n"));
            for line in wrap(body, 76) {
                out.push_str(&format!("    {line}\n"));
            }
        }
    }
    out
}

/// Greedy word wrap, so the notes read the same in any terminal.
fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_note_has_a_reason_attached() {
        for rows in [CONSOLE, RECOVERY, RED_HERRINGS] {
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
        assert!(out.contains('e'));
        assert!(out.contains("IPQ807x#"));
        assert!(out.contains("option `2`"));
    }

    #[test]
    fn wrapping_keeps_every_word_and_respects_the_width() {
        let text = "one two three four five six seven eight nine ten eleven twelve";
        let lines = wrap(text, 20);
        assert!(lines.iter().all(|l| l.chars().count() <= 20), "{lines:?}");
        assert_eq!(lines.join(" "), text);
        // A single word longer than the width is emitted rather than lost.
        assert_eq!(
            wrap("supercalifragilistic", 5),
            vec!["supercalifragilistic"]
        );
    }
}
