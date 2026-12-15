# Using `ecw336`

Everything here is read-only analysis of files you supply. The writes it
describes are yours to run over a console you control. Read
[`../SAFETY.md`](../SAFETY.md) first.

## Install

Prebuilt binaries are on the
[latest release](https://github.com/ParkWardRR/engenius-ecw336-wifi6e-firmware-tools/releases/latest).

```console
$ R=https://github.com/ParkWardRR/engenius-ecw336-wifi6e-firmware-tools/releases/latest/download
$ curl -LO $R/ecw336-x86_64-unknown-linux-musl      # or -aarch64-apple-darwin, etc.
$ curl -LO $R/SHA256SUMS
$ sha256sum -c SHA256SUMS --ignore-missing
$ chmod +x ecw336-x86_64-unknown-linux-musl && mv ecw336-* ecw336
```

From source: `cargo build --release` — no dependencies outside the standard
library. `scripts/dist.sh [version]` builds the release matrix.

## Commands

```console
ecw336 inspect    <image.bin> [--key <16hex>]
ecw336 verify-ubi <factory.ubi> [--board <name>[,<name>...]]
ecw336 envcheck   <printenv.txt> [--strict]
ecw336 mtd        [--backup]
ecw336 recovery
ecw336 serial     [--prefix PPPP] [--seq N | --suffix SSSS] [--model <CODE|NAME>]
ecw336 snextra    [--prefix PPPP] [--seq N | --suffix SSSS] [--model <CODE|NAME>]
ecw336 check      <serial12>
ecw336 board
```

### Identifying an image

```console
$ ecw336 inspect ECW336_1.8.118-12.bin
file        : ECW336_1.8.118-12.bin (36721234 bytes)
vendor_id   : 257
product_id  : 291 (ECW336)
board       : ap-hk01-c6 (qcom,ipq8074-ap-hk01-c6)
fw_type     : 0
model       : ECW336
magic       : 0x12345678 (ok)
verdict     : an ECW336 image — the board this tool is for
```

Senao header fields are big-endian at fixed offsets: `vendor_id` `0x04`,
`product_id` `0x08`, `firmware_type` `0x1C`, payload `md5sum` `0x28`, vendor
`chksum` `0x58` (never read by the upgrade path), `magic` `0x5C`, `model`
`0x88`. `product_id` is `291` across firmware `1.6.67-1` … `1.8.118-12`.

OpenWrt's `senao-factory.bin` build step XORs the whole header with an 8-byte
key and puts the key's tail in the magic field. `inspect` detects the known key
(`783c9ecf67b359ac`) automatically; pass `--key` for another, and a wrong key is
refused rather than silently decoded into garbage.

### Reading a `printenv` capture

```console
$ ecw336 envcheck env-2026-12-14.txt
boot vars   : complete
rootfsname  : absent (healthy — this generation boots without it)
ethaddr     : 88:dc:96:xx:xx:xx
sn          : …
snextra     : …
hw_id       : 01010123
hw_ver      : 0101
active slot : FW1 (active_fw=0)
write target: FW2 — the slot it is not running from
cloud_id    : absent — the silent default that routes the init at EnGenius Cloud…
slot switch : fw_setenv active_fw 1   (append-only; RAM-only until saveenv)
```

- **`active_fw` is the A/B selector** (`0` = FW1, `1` = FW2). `app_part` sits
  next to it and is **not** the selector. If `active_fw` is absent or is anything
  other than `0`/`1`, "the inactive slot" cannot be named, and envcheck refuses
  to print a plan rather than guessing.
- **`rootfsname` is absent on a healthy unit** of this generation, exactly as on
  the EWS377-FIT. Only `--strict` treats identity gaps as a failure.
- **`cloud_id` is absent on a stock unit.** That silent default routes the init
  at EnGenius Cloud, where `force_ac` / DHCP option 43 / mDNS are never read —
  which is why a self-hosted controller can look broken when nothing is. Setting
  it (`cloud_id=3`, private cloud) is one appended field and is reversible.
- Writes are **append-only** by construction. An empty value *deletes* a u-boot
  variable, so envcheck refuses to emit one.

### MTD layout (256 MiB Winbond NAND)

From a live unit's `mtdparts`. Resolve by **name**, never index:

```
0:SBL1 1M@0 · 0:MIBIB 1M@0x100000 · 0:QSEE 3M@0x200000 · 0:DEVCFG 512K@0x500000
0:APDP 512K@0x580000 · 0:RPM 512K@0x600000 · 0:CDT 512K@0x680000
0:APPSBLENV 512K@0x700000 · 0:APPSBL 6784K@0x780000
cert 384K@0xe20000 · userconfig 640K@0xe80000 · crashdump 384K@0xf20000
0:ART 512K@0xf80000
rootfs 113408K@0x1000000 · 0:WIFIFW 9M@0x7ec0000
rootfs_1 113408K@0x87c0000 · 0:WIFIFW_1 9M@0xf680000
0:ETHPHYFW 512K@0xff80000
```

`0:BOOTCONFIG` / `0:BOOTCONFIG1` **do not exist** on this unit, and the env
partition is 512K at `0x700000` — not the 256K at `0x40000` that a desk analysis
of the images suggested.

**The rootfs labels swap with the active slot.** Booted from FW2, u-boot calls
`0x87c0000` `rootfs` and `0x1000000` `rootfs_1`: `rootfs` always means "the slot
I am running from", so it is never the write target and `rootfs_1` always is.
Re-read `/proc/mtd` after a slot switch.

`ecw336 mtd --backup` prints the four to capture first: `0:APPSBLENV` (the only
copy of the identity), `0:ART`, `cert`, `0:ETHPHYFW`.

### Hardware variants

Recovery steps differ by hardware revision, and `hw_id` and `product_id` are
different namespaces:

| | EWS377AP v3 (earlier) | EWS377-FIT | **ECW336** |
|---|---|---|---|
| board (`compatible`) | `ap-hk07` | `ap-hk07` | **`ap-hk01-c6`** |
| RAM | 1 GiB | 512 MiB | 1 GiB |
| u-boot | 2.0.0, `=>`, 5 s "press a key" | 2016.01 V2.1.0, banner `EWS377AP-FIT`, menu — press `4` | **2016.01-ECW336 V1.0.0** (Jun 2022), banner `ECW336`, same menu — `4`+CR, ~2 s |
| prompt | `=>` | `IPQ807x# ` | `IPQ807x# ` — same string, so it identifies the u-boot, **not** the board |
| MAC source | ART | u-boot env + `cert`; ART has placeholders | **env `ethaddr` ONLY** — u-boot reports the ART copy invalid |
| Stock console | — | password-protected; documented `admin` rejected | `askfirst` → `login:`; no known password on a used unit |
| `rootfsname` | present | absent (healthy) | absent (healthy) |
| extra partitions | — | `cert`, `userconfig`, `crashdump` (ART is `mtd12`) | same three **plus `0:ETHPHYFW`, `0:WIFIFW`/`_1`** (ART also `mtd12`) |
| TFTP recovery | none found | none found | **yes — boot-menu option `2`** |
| uplink PHY | — | — | **Aquantia 10G** (`0x31c3`/`0x1c22`), firmware from `0:ETHPHYFW` |

Sources: three ECW336 units on the bench, and — for the ap-hk07 columns — the
[hardware variants](https://github.com/ParkWardRR/openwrt-engenius-ews377ap-ecw230-ews377fit/blob/main/docs/hardware-variants.md)
write-up in the OpenWrt repo.

### `hw_id` vs `product_id`

A live ECW336's env carries `hw_id=01010123` = vendor `0x0101` (257) + `0x0123`
(291), which agrees with the header `product_id` exactly. That agreement is the
exception: on the EWS377-FIT the env reports `hw_id=0101012B` (`0x012B` = 299)
while the header says **300**. Whether that is a separate hardware numbering, an
off-by-one or a board-revision difference is unknown, so treat `hw_id` as
informational. `envcheck` echoes `hw_id`/`hw_ver` so you can compare the env
against a `cert` record.

### Serials

The ECW336's model code is **`E4T`**, read off a real unit's env `snextra` and
matching the EnGenius Private Cloud model table. It is the counter-example to
the `X4n` pattern the ap-hk07 trio suggests, so nothing may assume a leading
`X`.

```console
$ ecw336 serial --prefix 2290 --seq 1        # 4-char prefix + E4T + base-27 sequence + check char
2290E4T111DR
$ ecw336 snextra --prefix 2290 --seq 1       # that serial + eight '*' = env field 19
2290E4T111DR********
$ ecw336 check 2290E4T111DR
valid     : true
model_code: E4T
model     : ECW336
shape     : matches the factory layout
```

A serial is `YY` + month (`1`–`9`, `A`–`C`) + factory digit + 3-char model code +
4 base-27 sequence digits + check character. `--seq` encodes the sequence for you
(`--seq 1` → `111D`); `--suffix` passes 4 characters through verbatim. Only the
**check character** is ever validated, so a hand-built serial can be valid and
still obviously synthetic — which is what the advisory `shape` line reports.

**ECW336 caveat:** on the one unit whose env was captured, `snextra` read as a
bare 12-char serial rather than the `serial + ********` form the FIT uses. That
is a single observation, not a rule, so the length check is not loosened on the
strength of it — validate your own unit's value before assuming either shape.

### UBI config nodes

```console
$ ecw336 verify-ubi openwrt-factory.ubi --board hk01,hk07
fit configs      : config@hk01, config@hk07, …
```

**A config slot name is not a board identity.** Stock ECW336 firmware boots out
of `config@hk07`, and both vendors ship the same ~25 QSDK reference slots. Read
the DTB's `compatible` to identify hardware; this command only tells you which
slots an image actually carries, which matters because `bootipq` refuses to boot
from NAND without a slot it recognises.

### Console and recovery notes

`ecw336 uart` prints how to get a console — adapter and wiring, the per-board
pin orders, the checks that tell a wiring fault from a lying capture from a dead
board, how to tell this board from an ap-hk07 one, and a read-only first session
in three phases. `ecw336 recovery` prints the way back out: `4`+CR for the CLI,
`9`/`e` as unreachable keys, restoring the env from your own capture, TFTP option
`2`, RAM-only `setenv` until `saveenv`, the stale-clock check-in error, and the
open onboarding BSS to scan for after every reset. They are in the terminal on
purpose: that is where the mistake gets made. The long form is
[`docs/UART.md`](UART.md).

On this family UART is not the fallback, it is the **only** way in — the ECW
cloud firmware exposes no usable shell, so every env change starts at the
console.
