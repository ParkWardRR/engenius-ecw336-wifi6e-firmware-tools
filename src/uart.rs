//! Getting a console on an ECW336, and trusting what it tells you.
//!
//! On this firmware line UART is not the fallback — it is the way in. The ECW
//! cloud builds expose no usable shell (dropbear can be started, but every
//! account is refused at the account level), so every bootloader-env change
//! starts at the console.
//!
//! Printed by `ecw336 uart` so it is in the terminal where the mistake would be
//! made. Everything here was measured on bench hardware; where a claim is one
//! observation rather than a rule, it says so.

/// Adapter, rate and wiring.
pub const HOOKUP: &[(&str, &str)] = &[
    (
        "3.3 V USB-TTL adapter, 115200 8N1",
        "The SoC console is `ttyMSM0` at `serial@78B3000`. Set the adapter to 3.3 V — 5 V on \
         this header can damage the SoC's UART. Confirm the rate by a legible boot banner.",
    ),
    (
        "GND to GND, adapter RX to board TX, adapter TX to board RX",
        "And do NOT wire VCC. These are PoE-powered; the adapter's 3.3 V rail has nothing to \
         do and everything to break.",
    ),
    (
        "The pin order is per board, and this one is mirrored relative to the EWS377-FIT",
        "A harness that works on a FIT and is moved here in the same orientation wires RX and \
         TX to GND and VCC instead. Find the `V` end from the silkscreen (the FIT marks it \
         with an arrow) or by probing for the steady rail, and count from there rather than \
         from the connector's shape.",
    ),
    (
        "Probing is non-destructive if you only listen",
        "Connect GND, put adapter RX on a candidate pad, power-cycle, and watch for bytes. Any \
         powered IPQ807x prints a bootloader banner within ~10 s, so each attempt is \
         conclusive. Only connect TX once text appears.",
    ),
];

/// Per-board headers, for anyone who owns more than one of these.
pub const PINOUT: &[(&str, &str, &str)] = &[
    (
        "ECW336 (ap-hk01-c6)",
        "4 pads, mirrored relative to the FIT; exact silkscreen not recorded here",
        "Flip a FIT harness end-for-end. Verify by probing before you connect TX.",
    ),
    (
        "EWS377-FIT (ap-hk07)",
        "4 pads `V G T R`, silkscreen arrow marks the `V` end",
        "`G`->GND, `T`->adapter RX, `R`->adapter TX, leave `V` open.",
    ),
    (
        "EWS377AP v3 (ap-hk07)",
        "`J2 UART`, pads `V G T R`, bottom-centre by `U9`/`U16`/`U17`",
        "Same wiring. Beware the `UART_BT` header immediately beside it — that one is \
         Bluetooth and gives you nothing.",
    ),
];

/// Checks that separate a wiring fault, a lying capture tool and a dead board
/// without touching the unit. Each one has cost a real session.
pub const PROOF: &[(&str, &str)] = &[
    (
        "`rx` near zero while `tx` climbs means wiring, not hardware",
        "Measured once as `rx 1 B` against `tx 800 B` across a full reboot cycle: 400 menu keys \
         went out, one byte came back, and the unit booted normally — so neither wire was \
         connected. An adapter reporting `attached` says nothing about the three jumpers at \
         the AP end.",
    ),
    (
        "A byte rate above ~11.5 KB/s is impossible at 115200 8N1",
        "If your capture shows more, the capture path is lying, not the device. A wedged \
         recorder replaying a stale buffer produced a convincing init-respawn loop at 490 KB/s \
         — 42x line rate — on an AP that was not even powered. Two corroborations: no banner \
         in the power-on window, and the flood continued after power was cut.",
    ),
    (
        "A climbing `rx` only proves the board's TX",
        "Send a bare CR and require a login banner or the u-boot prompt back before trusting \
         your own TX.",
    ),
    (
        "Run exactly one reader on the tty",
        "Two readers split the byte stream and neither copy is a valid log — and it looks like \
         a loose wire: captures come back ~25 % complete with 16-24 byte dropouts, while the \
         printable-byte ratio still reads 100 % because dropped bytes vanish rather than \
         corrupt. `lsof` misses the character device; enumerate real FD holders through \
         /proc/*/fd.",
    ),
    (
        "`carrier = 0` plus a silent console is ambiguous",
        "It is equally consistent with \"unpowered\" and with \"powered, cable loose, console \
         unwired\". Get one positive signal — a DHCP lease, an HTTP response, a current draw \
         you trust — before declaring hardware dead.",
    ),
];

/// The thing that most often sends people down the wrong path: using the prompt
/// as a board identity.
pub const IDENTITY: &[(&str, &str)] = &[
    (
        "The prompt belongs to the u-boot generation, not to the board",
        "`IPQ807x# ` is NOT an ECW336 tell: an EWS377AP-FIT on the same bench printed it 44 \
         times and `(IPQ) #` not once. Older ap-hk07 notes claiming `(IPQ) #` describe an \
         earlier u-boot. Do not use the prompt to tell the two boards apart.",
    ),
    (
        "Use the banner or `Platform Name:`",
        "The banner reads `2016.01-ECW336` here versus `2016.01-EWS377AP-FIT` / `-ECW230` on \
         the ap-hk07 line, and `Platform Name:` prints `ap-hk01-c6` versus `ap-hk07`.",
    ),
    (
        "The DT `model` string is worthless for this",
        "It reads `IPQ8074/AP-HK07` on both boards, and a live ECW336 boots out of a FIT config \
         slot *named* `config@hk07`. Read the DTB's `compatible`.",
    ),
    (
        "`machid` does not separate them either",
        "Both report `machid=0x8010006`; they differ in `hw_id` (`01010123` here, `0101012B` on \
         the FIT). For the silicon class, match `qcom,msm-id`: `0x156`/`0x185` is the \
         IPQ8072A hk07-class part this board shares, `0x158`/`0x188` is a different IPQ807x SKU.",
    ),
];

/// A first session, in order. Gather, do not modify.
pub const PHASES: &[(&str, &str)] = &[
    (
        "Phase 0 - passive boot capture, no keypress",
        "Let it boot untouched and keep the capture running. You want the u-boot banner and \
         version, `machid`, `soc_hw_version`, the DRAM/NAND probe lines, the partition table \
         u-boot prints, and the kernel's `Creating N MTD partitions` lines — that last one is \
         the real MTD map, which the DTS omits. Note whether it reaches an `askfirst` login \
         and any recovery hints it offers.",
    ),
    (
        "Phase 1 - the u-boot console, read-only",
        "Press `4`+CR inside the ~2 s countdown. Then: `printenv` (capture ALL of it — this is \
         the backup you restore from), `bdinfo`, `echo $machid`, `echo $soc_hw_version`, \
         `nand info`, `mtdparts`, `help | sort` to see which recovery verbs this build has. \
         Do NOT run `env default -a`, `saveenv`, `nand erase` or `nand write` on a gathering \
         pass.",
    ),
    (
        "Phase 2 - the OS, if a shell is reachable",
        "Console is `askfirst` -> login, and on a used unit there is usually no known password; \
         the ECW cloud line refuses every account over SSH too. If you do get in, stay \
         read-only: `cat /proc/mtd` (names + index + size, the single most useful artifact), \
         `ls -R /proc/boot_info`, `fw_printenv` to cross-check the u-boot env, `ubinfo -a`, \
         `cat /sys/firmware/devicetree/base/model`, and \
         `dmesg | grep -iE 'mtd|nand|ubi|partition|qcn|art'`. If there is no shell, Phase 0 and \
         1 already gave you the map — don't force it.",
    ),
    (
        "Keep the deliverables, and treat them as secrets",
        "The full log, the `printenv` dump, `/proc/mtd`, and a photo of the header pinout. The \
         printenv is this board's only copy of its MAC and serial, and MAC+serial is a \
         credential (the controller pre-shared key derives from them) — encrypt it at rest and \
         never attach one to an issue or a chat.",
    ),
];

/// Two keys on the boot menu that should be treated as absent.
pub const MENU: &[(&str, &str)] = &[
    (
        "`4`+CR gets you the CLI",
        "The countdown is about 2 s, and a bare `4` with no CR does not select the item. On \
         older ap-hk07 u-boot 2.0.0 the equivalent is a 5 s \"press a key\" at a `=>` prompt.",
    ),
    (
        "`9` TFTP-writes the bootloader",
        "One keystroke from the item you want. There is no recovery from a bad bootloader \
         write on this board.",
    ),
    (
        "`e` erases the environment",
        "On this board that is permanent identity loss: the env is the only copy of the MAC. \
         Treat `9` and `e` as keys that are not on the keyboard.",
    ),
    (
        "`2` is the one that saves you",
        "TFTP a known-good rootfs over the wire. The ap-hk07 units never offered this, so it \
         is the one recovery story that is better here. It does not recover the env.",
    ),
];

/// Render the whole guide as `ecw336 uart` prints it.
pub fn render() -> String {
    let mut out = String::new();
    out.push_str(
        "\nUART is not the fallback on this firmware line — it is the way in. The ECW cloud\n\
         builds expose no usable shell, so every bootloader-env change starts here.\n",
    );
    out.push_str(&section("Hookup", HOOKUP));
    out.push_str("\nConsole headers\n---------------\n");
    for (board, header, wiring) in PINOUT {
        out.push_str(&format!("\n* {board}\n"));
        for line in wrap(header, 76) {
            out.push_str(&format!("    {line}\n"));
        }
        for line in wrap(wiring, 76) {
            out.push_str(&format!("    {line}\n"));
        }
    }
    for (title, rows) in [
        ("Prove the link before you believe the silence", PROOF),
        ("Which board am I looking at?", IDENTITY),
        ("Boot menu", MENU),
        ("A first session, in order", PHASES),
    ] {
        out.push_str(&section(title, rows));
    }
    out.push_str("\nFull write-up: docs/UART.md. If it will not boot: `ecw336 recovery`.\n");
    out
}

/// One `* heading` + wrapped body block per row.
pub(crate) fn section(title: &str, rows: &[(&str, &str)]) -> String {
    let mut out = format!("\n{title}\n{}\n", "-".repeat(title.chars().count()));
    for (head, body) in rows {
        out.push_str(&format!("\n* {head}\n"));
        for line in wrap(body, 76) {
            out.push_str(&format!("    {line}\n"));
        }
    }
    out
}

/// Greedy word wrap, so the notes read the same in any terminal.
pub(crate) fn wrap(s: &str, width: usize) -> Vec<String> {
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
    fn every_note_explains_itself() {
        for rows in [HOOKUP, MENU, PROOF, IDENTITY, PHASES] {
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
    fn the_prompt_is_not_offered_as_a_board_identity() {
        let out = render();
        // The correction has to be in the output, not just in a comment: the
        // prompt is a u-boot-generation trait and reading it as a board id is
        // the mistake this section exists to stop.
        assert!(out.contains("u-boot generation"));
        assert!(out.contains("Platform Name:"));
        assert!(out.contains("ap-hk01-c6"));
        assert!(out.contains("compatible"));
    }

    #[test]
    fn the_wiring_rules_and_the_unreachable_keys_are_printed() {
        let out = render();
        assert!(out.contains("do NOT wire VCC") || out.contains("not wire VCC"));
        assert!(out.contains("115200 8N1"));
        assert!(out.contains("11.5 KB/s"));
        assert!(out.contains("`9`"));
        assert!(out.contains("`e`"));
        assert!(out.contains("`2`"));
        // Every board's header is listed, since owning two is how harnesses get
        // moved between them.
        for (board, _, _) in PINOUT {
            assert!(out.contains(board), "{board} missing from the pinout table");
        }
    }

    #[test]
    fn wrapping_keeps_every_word_and_respects_the_width() {
        let text = "one two three four five six seven eight nine ten eleven twelve";
        let lines = wrap(text, 20);
        assert!(lines.iter().all(|l| l.chars().count() <= 20), "{lines:?}");
        assert_eq!(lines.join(" "), text);
        assert_eq!(
            wrap("supercalifragilistic", 5),
            vec!["supercalifragilistic"]
        );
    }
}
