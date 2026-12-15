//! `ecw336` — CLI for the EnGenius ECW336 (Senao `ap-hk01-c6`, Wi-Fi 6E).
//!
//! Unofficial. Reads image files, `printenv` captures and nothing else; it
//! never touches a device, a network or a bootloader.

use std::process::ExitCode;

use ecw336::header::{self, Product};
use ecw336::{env, mtd, recovery, serial, uart, ubi};

const PELEGRUN: &str =
    "https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools";

fn usage() -> String {
    format!(
        "ecw336 — EnGenius ECW336 (ap-hk01-c6, Wi-Fi 6E) firmware tool (unofficial)

USAGE:
  ecw336 inspect    <image.bin> [--key <16hex>]   # Senao header: SKU, board, model
  ecw336 verify-ubi <factory.ubi> [--board <name>[,<name>...]]
  ecw336 envcheck   <printenv.txt> [--strict]     # completeness, identity, A/B slot
  ecw336 mtd        [--backup]                    # verified NAND layout
  ecw336 uart                                     # console hookup, pinouts, a first session
  ecw336 recovery                                 # boot menu, env restore, red herrings
  ecw336 serial     [--prefix PPPP] [--seq N | --suffix SSSS] [--model <CODE|NAME>]
  ecw336 snextra    [--prefix PPPP] [--seq N | --suffix SSSS] [--model <CODE|NAME>]
  ecw336 check      <serial12>                    # validity + factory shape
  ecw336 board                                    # what this board is, and is not

This board: product_id 291, model code E4T (NOT an X4n code), compatible
qcom,ipq8074-ap-hk01-c6, IPQ8072A + QCN9074 6 GHz + an Aquantia 10G PHY whose
firmware loads from 0:ETHPHYFW.

There is NO rehead command here. Rewriting a Senao header's product_id is a
plausible cross-flash only between SKUs that share a board, and the ECW336 is
the only SKU on ap-hk01-c6: 282/300/284 are ap-hk07. `inspect` says so when it
is handed one of those images. The ap-hk07 trio's re-head tool is Pelegrún,
which refuses 291 for the same reason:
{PELEGRUN}

envcheck is read-only. On this board the u-boot env is the ONLY copy of the MAC
and serial (u-boot reports the ART copy invalid), so a capture is identity
material: keep it as a secret and never `env default -a` without it. envcheck
prints the fw_setenv/setenv line a slot switch would need, and refuses to print
one against an env that is missing boot variables.

A serial is YY + month(1-9,A-C) + factory digit + model code + 4 base-27
sequence digits + check char. --model defaults to E4T here; --seq encodes the
sequence (--seq 1 => 111D), --suffix passes 4 chars through verbatim. Only the
check character ever validates, so `check` also reports, advisorily, whether a
serial is shaped like a factory one."
    )
}

fn arg_val(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1).cloned())
}

/// Restore the default SIGPIPE disposition.
///
/// Rust ignores SIGPIPE, so `ecw336 uart | head` turns a closed pipe into an
/// EPIPE write error and panics on it — a stack-trace for the normal act of
/// reading long output through a pager. With the default handler the process
/// dies quietly on the signal, like every other CLI. Declared directly rather
/// than via the `libc` crate: this tool has no dependencies outside std, and
/// `signal` is already linked on every unix target it ships for.
#[cfg(unix)]
fn restore_sigpipe() {
    const SIGPIPE: i32 = 13;
    const SIG_DFL: usize = 0;
    extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    unsafe { signal(SIGPIPE, SIG_DFL) };
}

#[cfg(not(unix))]
fn restore_sigpipe() {}

fn main() -> ExitCode {
    restore_sigpipe();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };

    let result: Result<(), String> = match cmd {
        "inspect" => cmd_inspect(rest),
        "verify-ubi" => cmd_verify_ubi(rest),
        "envcheck" => cmd_envcheck(rest),
        "mtd" => cmd_mtd(rest),
        "uart" => {
            print!("{}", uart::render());
            Ok(())
        }
        "recovery" => {
            print!("{}", recovery::render());
            Ok(())
        }
        "serial" => cmd_serial(rest),
        "snextra" => cmd_snextra(rest),
        "check" => cmd_check(rest),
        "board" => cmd_board(),
        "version" | "--version" | "-V" => {
            println!("ecw336 {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "-h" | "--help" | "help" | "" => {
            println!("{}", usage());
            Ok(())
        }
        other => Err(format!("unknown command: {other}\n\n{}", usage())),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn key_arg(a: &[String]) -> Result<Option<header::Key>, String> {
    arg_val(a, "--key")
        .map(|k| header::parse_key(&k).map_err(|e| e.to_string()))
        .transpose()
}

fn with_key_hint(msg: String) -> String {
    if msg.starts_with("bad Senao magic") {
        format!("{msg}\nhint: an OpenWrt-built senao-factory.bin is XOR-obfuscated; if it uses a key other than the built-in one, pass --key <16 hex digits> (mksenaofw -m)")
    } else {
        msg
    }
}

fn cmd_inspect(a: &[String]) -> Result<(), String> {
    let path = a.first().ok_or("inspect: missing <image.bin>")?;
    let key = key_arg(a)?;
    let data = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
    let h =
        header::parse_with_key(&data, key.as_ref()).map_err(|e| with_key_hint(e.to_string()))?;
    let product = h.product();
    let board = product.board();
    println!("file        : {path} ({} bytes)", data.len());
    println!("vendor_id   : {}", h.vendor_id);
    println!("product_id  : {} ({})", h.product_id, product.label());
    println!("board       : {} ({})", board.label(), board.compatible());
    println!("fw_type     : {}", h.firmware_type);
    println!("model       : {}", h.model);
    match h.key {
        None => println!("magic       : {:#010x} (ok)", h.magic),
        Some(k) => {
            println!(
                "magic       : {:#010x} (key tail; header is XOR-obfuscated)",
                h.magic
            );
            println!(
                "xor key     : {}",
                k.iter().map(|b| format!("{b:02x}")).collect::<String>()
            );
        }
    }
    if product == Product::Ecw336 {
        println!("verdict     : an ECW336 image — the board this tool is for");
    } else if header::foreign_board(product) {
        println!(
            "verdict     : NOT an ECW336 image. {} is board {}; this tool's board is {}",
            product.label(),
            board.label(),
            header::Board::ApHk01C6.label()
        );
        println!(
            "              Do not try to make it fit by rewriting product_id: the payload keeps\n              that board's device tree, ethernet topology and calibration. Its own\n              tooling is Pelegrún — {PELEGRUN}"
        );
    } else {
        println!(
            "verdict     : board not established for product_id {} — no verdict. Read the\n              image's own device tree `compatible` before trusting it",
            h.product_id
        );
    }
    Ok(())
}

fn cmd_verify_ubi(a: &[String]) -> Result<(), String> {
    let path = a.first().ok_or("verify-ubi: missing <factory.ubi>")?;
    let boards: Vec<String> = arg_val(a, "--board")
        .map(|v| {
            v.split(',')
                .map(|b| b.trim().to_string())
                .filter(|b| !b.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let data = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
    let probe = boards.first().map(String::as_str).unwrap_or("");
    let result = ubi::check_factory_ubi(&data, probe).map_err(|e| e.to_string())?;
    println!("file             : {path} ({} bytes)", data.len());
    println!("kernel volume    : {} bytes", result.kernel_volume_bytes);
    println!("fit configs      : {}", result.configs.join(", "));
    let mut missing = Vec::new();
    for b in &boards {
        let present = result.configs.contains(&format!("config@{b}"));
        println!(
            "config@{b:<9}: {}",
            if present { "present" } else { "MISSING" }
        );
        if !present {
            missing.push(b.as_str());
        }
    }
    println!(
        "\nA config slot name is NOT a board identity: stock ECW336 firmware boots out of a\nslot named config@hk07, and both vendors ship the same ~25 QSDK reference slots.\nRead the DTB's `compatible` to identify hardware."
    );
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "kernel volume has no /configurations/config@{} node — bootipq will refuse to boot this image from NAND",
            missing.join(", config@")
        ))
    }
}

fn cmd_envcheck(a: &[String]) -> Result<(), String> {
    let path = a.first().ok_or("envcheck: missing <printenv.txt>")?;
    let strict = a.iter().any(|v| v == "--strict");
    let text = std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))?;
    let e = env::parse_printenv(&text);
    println!("file        : {path} ({} variables)", e.0.len());

    let missing = e.missing();
    if missing.is_empty() {
        println!("boot vars   : complete");
    } else {
        println!("boot vars   : MISSING {}", missing.join(", "));
    }
    if e.get("rootfsname").is_none() {
        println!("rootfsname  : absent (healthy — this generation boots without it)");
    }

    for k in env::IDENTITY {
        println!("{k:<12}: {}", e.get(k).unwrap_or("<absent>"));
    }
    let missing_id = e.missing_identity();
    if !missing_id.is_empty() {
        println!("identity    : MISSING {}", missing_id.join(", "));
    }
    if e.mac_is_placeholder() {
        println!(
            "identity    : ethaddr is the Qualcomm placeholder {}, not an EnGenius MAC.\n              This capture does NOT contain the unit's identity",
            env::DUMMY_MAC
        );
    }

    match e.active_slot() {
        Ok(slot) => {
            println!(
                "active slot : {} (active_fw={})",
                slot.label(),
                slot.value()
            );
            println!(
                "write target: {} — the slot it is not running from",
                slot.other().label()
            );
        }
        Err(err) => println!("active slot : {err}"),
    }
    match e.get("cloud_id") {
        None => println!(
            "cloud_id    : absent — the silent default that routes the init at EnGenius Cloud,\n              where force_ac / DHCP opt-43 / mDNS are never read"
        ),
        Some(v) => println!("cloud_id    : {v}"),
    }
    match e.plan_switch_slot() {
        Ok(cmd) => println!("slot switch : {cmd}   (append-only; RAM-only until saveenv)"),
        Err(err) => println!("slot switch : refused — {err}"),
    }

    println!(
        "\nThis env is the only copy of the MAC and serial on this board. Keep the capture\nas a secret (the controller pre-shared key derives from them) and never run\n`env default -a` without it in hand."
    );

    let incomplete = !missing.is_empty() || (strict && !missing_id.is_empty());
    if incomplete {
        Err("env is not safe to write to in this state".into())
    } else {
        Ok(())
    }
}

fn cmd_mtd(a: &[String]) -> Result<(), String> {
    let backup_only = a.iter().any(|v| v == "--backup");
    if backup_only {
        println!("Capture these first, in this order:");
        for name in mtd::BACKUP_FIRST {
            let p = mtd::find(name).expect("BACKUP_FIRST names exist in LAYOUT");
            println!(
                "  {:<12} {:>8} @ {:#011x}  {}",
                p.name,
                mtd::human(p.size),
                p.offset,
                p.note.unwrap_or("")
            );
        }
        return Ok(());
    }
    println!("{:<12} {:>8} {:>12}  note", "name", "size", "offset");
    for p in mtd::LAYOUT {
        println!(
            "{:<12} {:>8} {:>12}  {}",
            p.name,
            mtd::human(p.size),
            format!("{:#011x}", p.offset),
            p.note.unwrap_or("")
        );
    }
    println!(
        "\n256 MiB Winbond NAND, read off a live unit. Resolve by NAME, never by index or a\nremembered offset: `rootfs` always means the slot you booted from and `rootfs_1`\nthe spare, so the pair swaps after a slot switch. Re-read /proc/mtd afterwards."
    );
    Ok(())
}

/// The sequence field (serial positions 8-11).
fn seq_arg(a: &[String], cmd: &str) -> Result<String, String> {
    match (arg_val(a, "--suffix"), arg_val(a, "--seq")) {
        (Some(_), Some(_)) => Err(format!("{cmd}: pass --suffix or --seq, not both")),
        (Some(s), None) => Ok(s),
        (None, Some(n)) => {
            let seq: u32 = n
                .parse()
                .map_err(|_| format!("{cmd}: --seq wants a non-negative integer, got {n:?}"))?;
            Ok(serial::seq4(seq))
        }
        (None, None) => Ok(serial::seq4(1)),
    }
}

/// `--model` defaults to this board's own code. A 3-char code passes through;
/// a product name is resolved.
fn model_code_arg(a: &[String], cmd: &str) -> Result<String, String> {
    let Some(m) = arg_val(a, "--model") else {
        return Ok(serial::ECW336_CODE.to_string());
    };
    if m.len() == 3 {
        return Ok(m);
    }
    serial::code_for_model_name(&m)
        .map(str::to_string)
        .ok_or(format!(
            "{cmd}: {m:?} is neither a 3-char model code nor a product name this build knows \
             (pass the code, or drop --model for this board's own {})",
            serial::ECW336_CODE
        ))
}

fn cmd_serial(a: &[String]) -> Result<(), String> {
    let model = model_code_arg(a, "serial")?;
    if let Some(old) = arg_val(a, "--from-legacy") {
        if arg_val(a, "--prefix").is_some() || arg_val(a, "--seq").is_some() {
            return Err(
                "serial: --from-legacy carries its own date and sequence; drop --prefix/--seq"
                    .into(),
            );
        }
        let s = serial::convert_legacy_serial(&old, &model).map_err(|e| e.to_string())?;
        println!("{s}");
        return Ok(());
    }
    let prefix = arg_val(a, "--prefix").unwrap_or_else(|| "SWLW".to_string());
    let suffix = seq_arg(a, "serial")?;
    let s = serial::make_serial(&prefix, &model, &suffix).map_err(|e| e.to_string())?;
    println!("{s}");
    Ok(())
}

fn cmd_snextra(a: &[String]) -> Result<(), String> {
    let model = model_code_arg(a, "snextra")?;
    let prefix = arg_val(a, "--prefix").unwrap_or_default();
    let suffix = seq_arg(a, "snextra")?;
    let s = serial::make_snextra(&prefix, &model, &suffix).map_err(|e| e.to_string())?;
    println!("{s}");
    Ok(())
}

fn cmd_check(a: &[String]) -> Result<(), String> {
    let s = a.first().ok_or("check: missing <serial12>")?;
    let ok = serial::validate_serial(s);
    let mc = serial::model_code(s)
        .map(str::to_string)
        .unwrap_or_else(|_| "?".into());
    println!("serial    : {s}");
    println!("valid     : {ok}");
    println!("model_code: {mc}");
    println!(
        "model     : {}",
        serial::model_name(&mc).unwrap_or("unknown code")
    );
    if mc != serial::ECW336_CODE && serial::model_name(&mc).is_some() {
        println!(
            "note      : {} is not this board — the ECW336's code is {}",
            serial::model_name(&mc).unwrap_or(&mc),
            serial::ECW336_CODE
        );
    }
    let notes = serial::shape_notes(s);
    if notes.is_empty() {
        println!("shape     : matches the factory layout");
    } else {
        println!("shape     : NOT factory-shaped (advisory)");
        for n in notes {
            println!("            - {n}");
        }
    }
    if ok {
        Ok(())
    } else {
        Err("check character does not match".into())
    }
}

/// What this board is, and what it is not — the one-screen answer to "can I
/// flash an EWS377 image onto it".
fn cmd_board() -> Result<(), String> {
    println!(
        "{:<5} {:<12} {:<12} {:<4} compatible",
        "id", "model", "board", "code"
    );
    for p in [
        Product::Ecw336,
        Product::Ews377ApV3,
        Product::Ews377Fit,
        Product::Ecw230V3,
        Product::Ecw230,
        Product::Ecw230S,
        Product::Ews377ApV2,
    ] {
        let code = serial::MODEL_CODES
            .iter()
            .find(|(_, name)| *name == p.label())
            .map(|(c, _)| *c)
            .unwrap_or("-");
        let mark = if p == Product::Ecw336 {
            "<- this tool"
        } else if header::foreign_board(p) {
            "foreign board"
        } else {
            ""
        };
        println!(
            "{:<5} {:<12} {:<12} {:<4} {:<24} {}",
            p.id(),
            p.label(),
            p.board().label(),
            code,
            p.board().compatible(),
            mark
        );
    }
    println!(
        "\nSame IPQ8072A silicon as ap-hk07 (qcom,msm-id = <0x156 0x185>), different board:\nethernet on dp4+dp5 instead of dp5+dp6, an Aquantia 10G PHY whose firmware loads\nfrom 0:ETHPHYFW, and a QCN9074 6 GHz Pine card on PCIe RC0 that the ap-hk07 DTS\nknows nothing about. `unknown` means no DTB was diffed — not \"compatible\"."
    );
    Ok(())
}
