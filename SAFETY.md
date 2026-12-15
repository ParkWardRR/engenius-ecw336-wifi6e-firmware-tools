# SAFETY

This tool cannot brick an ECW336: it reads files and prints findings, and the
one write it ever *describes* — a single `fw_setenv` field — it refuses to
describe against an environment it has not verified complete. The procedures
documented here can brick one. Read this before you open a case.

## The env is the only copy of this unit's identity

A stock ECW336 boots with `eth0..eth5 MAC Address from ART is not valid` and
falls back to the Qualcomm dummy `00:03:7f:ba:db:ad`. Its real EnGenius-OUI MAC
lives **only** in env `ethaddr` (the VAP MACs are `ethaddr`+1/+2/+3). On the
EWS377-FIT an env wipe was recoverable from the `cert` record; here it is
permanent identity loss — and the controller pre-shared key is derived from the
MAC and serial, so losing them loses adoption too.

- **Capture `printenv` before anything else.** It is the only backup of the
  unit's identity that exists. `ecw336 envcheck` will tell you whether the
  capture you took is actually complete.
- **Never `env default -a`** on a unit that still has `ethaddr` / `hw_id` /
  `sn` / `snextra`. Restore from your capture instead. If you have no choice:
  `env default -a` (RAM only) → re-enter the identity vars → `env save` →
  `env load` → verify → **cold boot** (full power removal, not `reset`).
- **A MAC plus a serial is a credential on this line**, not just identity. A
  "harmless" console transcript containing a `printenv` puts the whole identity
  on the wire. Treat captures as password-grade secrets, encrypt them at rest
  (`tar c <bundle> | age -p > <bundle>.tar.age`), and never attach one to an
  issue, pastebin, forum or chat.

## Two boot-menu keys do not exist

The Senao boot menu puts `9` (TFTP write **bootloader**) and `e` (**erase env**)
one keystroke from `4`, the CLI you actually want — and `4` needs a CR, inside a
~2 s countdown. Treat `9` and `e` as keys that are not on the keyboard rather
than as things to be careful around.

What *is* better here than on the ap-hk07 boards: u-boot has a working **TFTP
recovery path** (boot-menu option `2`), so a bad rootfs is recoverable over the
wire without JTAG. It does not recover the env.

## The console pin order is mirrored relative to the FIT

A harness that works on one target can be silently backwards on the next. The
EWS377-FIT and EWS377AP v3 both expose 4 pads **`V G T R`**, and the **ECW336's
order is mirrored relative to them**. Moving a harness between boards "in the
same orientation" wires RX and TX to GND and VCC instead. Read the silkscreen
every time you change model.

Wire **`G`→GND, `T`→adapter RX, `R`→adapter TX**, leave **`V`** open, and
**never drive `V`** on a PoE-powered unit. 115200 8N1 on `ttyMSM0` /
`serial@78B3000`.

Three checks that separate a wiring fault from a dead board without touching the
unit:

- **`rx` near zero while `tx` climbs ⇒ wiring, not hardware.** Any powered
  IPQ807x prints a bootloader banner within ~10 s of power-on; no banner means no
  RX wire. (Confirmed on a mirrored harness: `rx 1 B` against `tx 800 B` across a
  full reboot cycle. Flipping the connector end-for-end brought it up at once.)
- **A byte rate above ~11.5 KB/s is impossible at 115200 8N1 ⇒ the capture is
  lying.** A wedged recorder replaying a stale buffer produced a convincing fake
  at 42× line rate.
- **Prove both directions.** A climbing `rx` only proves the board's TX. Send a
  bare CR and require a login banner or the u-boot prompt back. Do not use the
  prompt string to identify the board — see below.

**The prompt is a u-boot-generation trait, not a board identity.** `IPQ807x# `
is not an ECW336 tell: an EWS377AP-FIT on the same bench printed it 44 times and
`(IPQ) #` not once. Identify the board from the u-boot banner
(`2016.01-ECW336` vs `2016.01-EWS377AP-FIT` / `-ECW230`) or from
`Platform Name:` (`ap-hk01-c6` vs `ap-hk07`). The DT `model` string reads
`IPQ8074/AP-HK07` on both and is worthless here.

And the inverse error: `carrier = 0` on the provisioning NIC plus a silent
console is equally consistent with "unpowered" and "powered, cable loose,
console unwired". Get one positive signal before declaring hardware dead.

## Only one reader on the tty

Two readers split the byte stream and neither copy is a valid log — and the
failure *looks* like a loose wire: captures come back ~25 % complete with 16–24
byte dropouts, while a printable-byte ratio still reads 100 % because dropped
bytes vanish rather than corrupt. `lsof` misses the character device; enumerate
real FD holders through `/proc/*/fd`.

## Resolve partitions by name, and re-read after a slot switch

Indices differ between units and **names are not positions either**: the A/B
rootfs labels are slot-relative. `rootfs` always means the slot currently booted
and `rootfs_1` the spare, so they swap — on this board `rootfs` was `0x1000000`
booted from FW1 and `0x87c0000` booted from FW2. Never map a partition name to a
remembered offset, and re-read `/proc/mtd` after switching slots.
`ecw336 mtd --backup` lists what to capture first.

Treat **`0:ART`** as read-only — never write it — and do not assume it holds the
MACs: on this board u-boot reports that copy invalid. `0:ETHPHYFW` holds the
Aquantia 10G PHY firmware, which has no equivalent on ap-hk07; without it the
uplink does not come up.

## Scan for an open BSS after every flash or reset

A factory-default EnGenius ECW AP brings up its Multi-AP/mesh onboarding temp
WDS link as an **unencrypted** BSS — no Privacy bit, no RSN, no WPA — alongside
the secured one, on a hidden SSID. A hidden SSID is not security. After any
flash, factory reset or config change, scan and **parse** for BSSes lacking
`RSN:`/`WPA:` rather than eyeballing SSID names, and match the unit's own MAC
*and* its locally-administered variants (base `ethaddr`, VAPs at +1/+2/+3,
`6a:`/`8e:`-prefixed forms). Adopting the AP to a controller is the proper fix;
disabling mesh/Multi-AP is the direct mitigation.

## Check the clock before blaming identity

A self-hosted controller rejects a check-in whose header timestamp is more than
~900 s stale with a distinct timestamp error — not the 404 an unknown serial
gets. An env wipe resets the clock, so this turns up right after the sessions
where you least want a red herring.

## Do not try to make an ap-hk07 image fit

`291` is the only SKU on `ap-hk01-c6`. Rewriting a Senao header's `product_id`
to or from `282`/`300`/`284` leaves the payload carrying the *other* board's
device tree, ethernet topology (`dp5`+`dp6` instead of `dp4`+`dp5`), PHY setup
and calibration — on this board that means no uplink at all, while the unit
reports the model you asked for. That is why there is no `rehead` command here,
and why [Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools)
refuses `291`.

A config slot name is not a board identity either: stock ECW336 firmware boots
out of a slot named `config@hk07`, and its DT `model` string reads
`IPQ8074/AP-HK07`. Both are stale Senao labels the EWS377-FIT carries too. Read
the DTB's `compatible`.

## Scope & legal

Unofficial; **not affiliated with, endorsed by, or supported by EnGenius or
Senao.** Those names are used only to identify the affected products. For
**interoperability, repair and self-hosting on hardware you own.** Do **not** use
this for warranty fraud, evading paid licensing on hardware you don't own, or
defeating theft protection. No vendor firmware is distributed here — you supply
your own images. Synthetic serials are unsupported/internal and may void
warranty or support. No warranty; use at your own risk. Licensed under the Blue
Oak Model License 1.0.0.
