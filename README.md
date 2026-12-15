# ecw336 — EnGenius ECW336 (Wi-Fi 6E) firmware tools

[![License](https://img.shields.io/badge/license-Blue%20Oak%201.0.0-blue)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-CLI-dea584?logo=rust&logoColor=white)
![Board](https://img.shields.io/badge/board-ap--hk01--c6-informational)
![Status](https://img.shields.io/badge/status-bench--verified-success)

Firmware and bootloader tooling for the **EnGenius ECW336**: a Wi-Fi 6E cloud AP
on Senao's `ap-hk01-c6` board — Qualcomm IPQ8072A, a QCN9074 6 GHz card, and an
Aquantia 10G PHY whose firmware lives in its own flash partition.

It is the same silicon and the same Senao image container as the `ap-hk07` trio
(EWS377AP v3 · EWS377-FIT · ECW230v3). **It is not the same board**, and that
resemblance is the whole reason this repo exists.

```console
$ ecw336 inspect ews377-fit-1.1.65-2.bin
product_id  : 300 (EWS377-FIT)
board       : ap-hk07 (qcom,ipq8074-ap-hk07)
verdict     : NOT an ECW336 image. EWS377-FIT is board ap-hk07; this tool's board is ap-hk01-c6
              Do not try to make it fit by rewriting product_id: the payload keeps
              that board's device tree, ethernet topology and calibration.
```

## What it does

| Command | What you get |
|---|---|
| `inspect <image.bin>` | Senao header: `vendor_id`, `product_id`, model, the board that SKU belongs to, and a verdict on whether the image is for this hardware. Handles the XOR-obfuscated headers OpenWrt's `senao-factory.bin` builds produce. |
| `envcheck <printenv.txt>` | Reads a `printenv` capture: are the boot variables complete, is the identity actually present, which A/B slot is running, which one a write may target, and the exact `fw_setenv` line a slot switch needs. Refuses to print a write plan for an incomplete env. |
| `mtd [--backup]` | The 256 MiB NAND layout read off a live unit, and the four partitions to capture before anything else. |
| `recovery` | The console, boot-menu and UART notes from three bench units, in the terminal where the mistake would be made. |
| `serial` / `snextra` / `check` | Code27 serial math for this board's model code `E4T`, and an advisory report on whether a serial is shaped like a factory one. |
| `verify-ubi <factory.ubi>` | Which `config@<board>` nodes a factory UBI's kernel volume carries — and why that name is *not* a board identity. |
| `board` | One screen: what this board is, which SKUs are foreign to it, and why. |

## What it deliberately does not do

- **No re-head.** Rewriting a Senao header's `product_id` is a plausible
  cross-flash only between SKUs that *share a board*, and the ECW336 is the only
  SKU on `ap-hk01-c6`. There is nothing to re-head to, so there is no command
  for it. The ap-hk07 trio's re-head tool is
  [Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools),
  which refuses product id `291` for the same reason.
- **No flashing, no network, no device access.** This reads files you give it
  and prints what it found. The writes it *describes* are yours to run over a
  console you control.

## The two facts that cost the most

1. **The u-boot env is the only copy of the MAC.** A stock ECW336 boots with
   `eth0..eth5 MAC Address from ART is not valid` and falls back to the Qualcomm
   dummy `00:03:7f:ba:db:ad`; the real EnGenius-OUI MAC exists nowhere but env
   `ethaddr` (VAP MACs are `ethaddr`+1/+2/+3). On the EWS377-FIT an env wipe is
   recoverable from the `cert` record — here it is **permanent identity loss**.
   Capture `printenv` before anything else and treat it as a secret: the
   controller pre-shared key derives from the MAC and serial.
2. **`e` and `9` sit on the boot menu next to the option you want.** `4`+CR is
   the CLI; `e` erases the env (see above) and `9` TFTP-writes the *bootloader*.
   Treat both as unreachable keys rather than as things to be careful around.

There *is* a real TFTP recovery path here (boot-menu option `2`) that the
ap-hk07 units never offered, so a bad rootfs is recoverable without JTAG. It
does not recover the env.

## Install

Prebuilt binaries are attached to the
[latest release](https://github.com/ParkWardRR/engenius-ecw336-wifi6e-firmware-tools/releases/latest):

```console
$ R=https://github.com/ParkWardRR/engenius-ecw336-wifi6e-firmware-tools/releases/latest/download
$ curl -LO $R/ecw336-x86_64-unknown-linux-musl
$ curl -LO $R/SHA256SUMS
$ sha256sum -c SHA256SUMS --ignore-missing
$ chmod +x ecw336-x86_64-unknown-linux-musl
```

Targets: `x86_64-unknown-linux-musl` (static), `aarch64-unknown-linux-gnu`,
`aarch64-apple-darwin`, `x86_64-apple-darwin`. macOS binaries are unsigned —
`xattr -d com.apple.quarantine <file>` if you fetch them with a browser.

From source: `cargo build --release` (no dependencies outside the standard
library). `scripts/dist.sh` builds the release matrix.

## Hardware reference

| | ECW336 | ap-hk07 trio |
|---|---|---|
| `compatible` | `qcom,ipq8074-ap-hk01-c6` | `qcom,ipq8074-ap-hk07` |
| `product_id` | `291` | `282` / `300` / `284` |
| model code | `E4T` (**not** an `X4n`) | `X44` / `X45` / `X42` |
| ethernet | `dp4` + `dp5`, Aquantia 10G PHY | `dp5` + `dp6` |
| 6 GHz | QCN9074 on PCIe RC0 | — |
| extra partitions | `cert`, `userconfig`, `crashdump`, **`0:ETHPHYFW`**, `0:WIFIFW`/`_1` | `cert`, `userconfig`, `crashdump` |
| MAC source | env `ethaddr` **only** | ART (v3) / env + `cert` (FIT) |
| u-boot | `2016.01-ECW336 V1.0.0`, prompt `IPQ807x# ` | `2.0.0` `=>` / `2016.01 V2.1.0` |
| TFTP recovery | **yes** — boot-menu `2` | none found |

`hw_id` and `product_id` are different namespaces. On this board they happen to
agree (`hw_id=01010123` = vendor `0x0101` + `0x0123` = 291); on the FIT they do
not (299 vs 300). Treat `hw_id` as informational.

Full detail, including the MTD table and the UART session notes, is in
[`docs/USAGE.md`](docs/USAGE.md). Read [`SAFETY.md`](SAFETY.md) before touching
hardware.

## Related

- [Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools)
  — the `ap-hk07` trio: re-head, no-UART A/B flash, TUI.
- [engenius-field-guide](https://github.com/ParkWardRR/engenius-field-guide) —
  the hardware and self-hosted controller guide.
- [openwrt-engenius-nss-edma](https://github.com/ParkWardRR/openwrt-engenius-nss-edma)
  — OpenWrt with Qualcomm NSS offload for these boards.

## Scope & legal

Unofficial. Not affiliated with EnGenius or Senao. For interoperability,
repair and self-hosting on hardware you own. Firmware work is never zero-risk:
nothing here can brick a unit on its own, but the procedures it documents can.
Licensed under the [Blue Oak Model License 1.0.0](LICENSE).
