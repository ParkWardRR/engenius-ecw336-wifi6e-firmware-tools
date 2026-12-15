# ecw336 — EnGenius ECW336 (Wi-Fi 6E) firmware tools

[![License](https://img.shields.io/badge/license-Blue%20Oak%201.0.0-blue)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-CLI-dea584?logo=rust&logoColor=white)
![Board](https://img.shields.io/badge/board-ap--hk01--c6-informational)
![Status](https://img.shields.io/badge/status-bench--verified-success)

A single static binary that reads **EnGenius ECW336** firmware images, bootloader
environments and serial numbers, tells you what they are, and prints the exact
steps a change would take. Everything in it was verified on three bench units —
Senao `ap-hk01-c6`: Qualcomm IPQ8072A, a QCN9074 6 GHz card, and an Aquantia 10G
PHY whose firmware lives in its own flash partition.

Seven things it is good for:

1. **Identify an image** before you upload it — SKU, board, and a verdict.
2. **Read a `printenv` capture** and say whether the unit's identity is actually
   in there.
3. **Plan an A/B slot switch** onto the slot that isn't running, with the literal
   `fw_setenv` line.
4. **Print the NAND map** off a live unit, and the four partitions to dump first.
5. **Get a serial console** on the thing, and prove the link before you believe
   its silence.
6. **Do the Code27 serial math** for this board's `E4T` model code.
7. **Say what the board is** — and which near-identical SKUs are foreign to it.

```console
$ ecw336 inspect ews377-fit-1.1.65-2.bin
product_id  : 300 (EWS377-FIT)
board       : ap-hk07 (qcom,ipq8074-ap-hk07)
verdict     : NOT an ECW336 image. EWS377-FIT is board ap-hk07; this tool's board is ap-hk01-c6
              Do not try to make it fit by rewriting product_id: the payload keeps
              that board's device tree, ethernet topology and calibration.
```

## Commands

| Command | What you get |
|---|---|
| `inspect <image.bin>` | Senao header: `vendor_id`, `product_id`, model, the board that SKU belongs to, and a verdict on whether the image is for this hardware. Handles the XOR-obfuscated headers OpenWrt's `senao-factory.bin` builds produce. |
| `envcheck <printenv.txt>` | Are the boot variables complete, is the identity actually present, which A/B slot is running, which one a write may target, and the exact `fw_setenv` line a slot switch needs. Refuses to print a write plan against an incomplete env. |
| `mtd [--backup]` | The 256 MiB NAND layout read off a live unit, and the four partitions to capture before anything else. |
| `uart` | How to get a console: adapter and wiring, the per-board pin orders, the checks that tell a wiring fault from a lying capture from a dead board, and a read-only first session in three phases. |
| `recovery` | The way back out: the boot menu, restoring an env from your own capture, and the failures that look like hardware and aren't. |
| `serial` / `snextra` / `check` | Code27 serial math for model code `E4T`, and an advisory report on whether a serial is shaped like a factory one. |
| `verify-ubi <factory.ubi>` | Which `config@<board>` nodes a factory UBI's kernel volume carries — and why that name is *not* a board identity. |
| `board` | One screen: what this board is, which SKUs are foreign to it, and why. |

Nothing here touches a device, a network or a bootloader. It reads the files you
hand it and prints what it found; the writes it *describes* are yours to run over
a console you control.

### Reading an env capture

`envcheck` is the command that earns its keep. The u-boot env is this board's
**only** copy of its MAC and serial, so a capture is both your backup and a
credential:

```console
$ ecw336 envcheck printenv.txt
file        : printenv.txt (17 variables)
boot vars   : complete
rootfsname  : absent (healthy — this generation boots without it)
ethaddr     : 00:03:7f:ba:db:ad
identity    : ethaddr is the Qualcomm placeholder 00:03:7f:ba:db:ad, not an EnGenius MAC.
              This capture does NOT contain the unit's identity
active slot : FW1 (active_fw=0)
write target: FW2 — the slot it is not running from
cloud_id    : absent — the silent default that routes the init at EnGenius Cloud,
              where force_ac / DHCP opt-43 / mDNS are never read
slot switch : fw_setenv active_fw 1   (append-only; RAM-only until saveenv)
```

Two invariants are baked into that output: write the **inactive** slot, and treat
the env as **append-only** — a valid-but-incomplete env is what bricks a unit, so
`envcheck` will not print a switch plan for one. `--strict` turns the warnings
into a non-zero exit for scripts.

### What to dump before you write anything

```console
$ ecw336 mtd --backup
Capture these first, in this order:
  0:APPSBLENV      512K @ 0x000700000  the u-boot env — the ONLY copy of this unit's MAC and serial. Back it up first, keep it as a secret.
  0:ART            512K @ 0x000f80000  RF calibration. On this board u-boot reports the MAC copy here invalid — back it up anyway, never write it.
  cert             384K @ 0x000e20000  second identity record on the FIT; on a used ECW336 do not assume it is populated.
  0:ETHPHYFW       512K @ 0x00ff80000  Aquantia 10G PHY firmware — ap-hk07 has no such partition. No uplink without it.
```

### Getting a console

On this family UART is not the fallback — the ECW cloud firmware exposes no
usable shell, so every env change starts at the header on the PCB. `ecw336 uart`
puts the hookup, the per-board pin orders (this board's is **mirrored** relative
to the EWS377-FIT's), the "is it the wiring or the board" checks, and a read-only
three-phase first session in the terminal. Long form:
[`docs/UART.md`](docs/UART.md).

Two of those checks in brief, because both have cost whole sessions: `rx` near
zero while `tx` climbs is wiring, not hardware; and a byte rate above ~11.5 KB/s
is impossible at 115200 8N1, so a capture showing more is lying to you. And the
prompt — `IPQ807x# ` — identifies the **u-boot generation, not the board**; use
the banner or `Platform Name:` instead.

### Serial numbers

```console
$ ecw336 serial --seq 1
SWLWE4T111DN

$ ecw336 check 2280X451RX6C
valid     : true
model_code: X45
model     : EWS377-FIT
note      : EWS377-FIT is not this board — the ECW336's code is E4T
shape     : matches the factory layout
```

MAC + serial is a **credential** on this platform — the controller pre-shared key
derives from the pair. Generated serials are for testing your own tooling.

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

Targets: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
`armv7-unknown-linux-musleabihf`, `arm-unknown-linux-musleabihf` (all static),
`aarch64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`. macOS
binaries are unsigned — `xattr -d com.apple.quarantine <file>` if you fetch them
with a browser.

### Raspberry Pi OS

A Pi with a USB-TTL adapter in it is the natural machine for this work, so it is
supported out of the box. The Pi builds are **statically linked**: the same file
runs on bullseye, bookworm and trixie, with nothing to install and no glibc
version to match.

```console
$ R=https://github.com/ParkWardRR/engenius-ecw336-wifi6e-firmware-tools/releases/latest/download
$ case "$(uname -m)" in \
    aarch64) T=aarch64-unknown-linux-musl ;; \
    armv7l)  T=armv7-unknown-linux-musleabihf ;; \
    armv6l)  T=arm-unknown-linux-musleabihf ;; \
  esac
$ curl -LO $R/ecw336-$T && curl -LO $R/SHA256SUMS
$ sha256sum -c SHA256SUMS --ignore-missing
$ chmod +x ecw336-$T
$ ./ecw336-$T uart
```

`uname -m` reports `aarch64` on the 64-bit image, `armv7l` on the 32-bit image
for a Pi 2–5, and `armv6l` on a Pi 1 / Zero / Zero W.

From source: `cargo build --release` (no dependencies outside the standard
library). `scripts/dist.sh` builds the release matrix, including the three static
Pi targets — they need no cross toolchain, because with no C dependencies
rustup's self-contained musl targets link with the bundled `rust-lld`.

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
| u-boot banner | `2016.01-ECW336 V1.0.0` | `2.0.0` / `2016.01 V2.1.0-EWS377AP-FIT` |
| TFTP recovery | **yes** — boot-menu `2` | none found |

`hw_id` and `product_id` are different namespaces. On this board they happen to
agree (`hw_id=01010123` = vendor `0x0101` + `0x0123` = 291); on the FIT they do
not (299 vs 300). Treat `hw_id` as informational.

The two facts that cost the most bench time:

1. **The u-boot env is the only copy of the MAC.** A stock ECW336 boots with
   `eth0..eth5 MAC Address from ART is not valid` and falls back to the Qualcomm
   dummy `00:03:7f:ba:db:ad`; the real EnGenius-OUI MAC exists nowhere but env
   `ethaddr` (VAP MACs are `ethaddr`+1/+2/+3). On the EWS377-FIT an env wipe is
   recoverable from the `cert` record — here it is **permanent identity loss**.
2. **`e` and `9` sit on the boot menu next to the option you want.** `4`+CR is
   the CLI; `e` erases the env (see above) and `9` TFTP-writes the *bootloader*.
   Treat both as unreachable keys rather than as things to be careful around.

There *is* a real TFTP recovery path here (boot-menu option `2`) that the
ap-hk07 units never offered, so a bad rootfs is recoverable without JTAG. It does
not recover the env.

Full detail — MTD table, env semantics, the UART session notes — is in
[`docs/USAGE.md`](docs/USAGE.md) and [`docs/UART.md`](docs/UART.md). Read
[`SAFETY.md`](SAFETY.md) before touching hardware, and
[`ROADMAP.md`](ROADMAP.md) for what is coming, what isn't, and the known gaps.

## No re-head here, by design

Rewriting a Senao header's `product_id` is a plausible cross-flash only between
SKUs that *share a board*, and the ECW336 is the only SKU on `ap-hk01-c6`. There
is nothing to re-head to, so there is no command for it; `inspect` says as much
when handed a 282/300/284 image. The ap-hk07 trio's re-head tool is
[Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools),
which refuses product id `291` for the same reason.

## Related

- [Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools)
  — the `ap-hk07` trio: re-head, no-UART A/B flash, TUI.
- [engenius-field-guide](https://github.com/ParkWardRR/engenius-field-guide) —
  the hardware and self-hosted controller guide.
- [openwrt-engenius-nss-edma](https://github.com/ParkWardRR/openwrt-engenius-nss-edma)
  — OpenWrt with Qualcomm NSS offload for these boards.

## Scope & legal

Unofficial. Not affiliated with EnGenius or Senao. For interoperability, repair
and self-hosting on hardware you own. Firmware work is never zero-risk: nothing
here can brick a unit on its own, but the procedures it documents can. Licensed
under the [Blue Oak Model License 1.0.0](LICENSE).
