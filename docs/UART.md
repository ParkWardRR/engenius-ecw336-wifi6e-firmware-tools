# UART on the ECW336 (and its ap-hk07 cousins)

On this firmware line the serial console is not the fallback — it is the way in.
The ECW cloud builds expose no usable shell (dropbear can be started, but every
account is refused at the account level), and the stock web UI will not change a
bootloader variable, so every `active_fw` switch, every identity restore and
every "which board is this actually" question starts at the header on the PCB.

`ecw336 uart` prints the short form of this page in the terminal, which is where
the mistakes happen. This is the long form.

Everything here is from bench hardware: three ECW336 units on u-boot
`2016.01-ECW336 V1.0.0` (Jun 2022), firmware `1.6.67-1` … `1.8.118-12`, plus
EWS377AP v3 / EWS377-FIT units on the same bench for comparison. Where something
is one observation rather than a rule, it says so.

---

## 1. Hookup

| | |
|---|---|
| adapter | 3.3 V USB-TTL. **Not 5 V** — 5 V on this header can damage the SoC UART. |
| line | 115200 8N1, no flow control |
| device | `ttyMSM0`, DT node `serial@78B3000` |
| wiring | GND ↔ GND · adapter **RX** ← board **TX** · adapter **TX** → board **RX** |
| VCC | **leave it open.** These are PoE-powered; the adapter's 3.3 V rail has nothing to do and everything to break. |

### Console headers, per board

| board | header | notes |
|---|---|---|
| **ECW336** (`ap-hk01-c6`) | 4 pads, **mirrored relative to the EWS377-FIT** | Exact silkscreen not recorded here. Flip a FIT harness end-for-end, and verify by probing before connecting TX. |
| EWS377-FIT (`ap-hk07`) | 4 pads `V G T R`, silkscreen **arrow marks the `V` end** | `G`→GND, `T`→adapter RX, `R`→adapter TX, `V` open. |
| EWS377AP v3 (`ap-hk07`) | `J2 UART`, pads `V G T R`, bottom-centre near `U9`/`U16`/`U17` | Same wiring. The `UART_BT` header immediately beside it is Bluetooth and gives you nothing. |

The mirrored pin order is the reason to re-read the silkscreen every time you
change model: a harness that works on a FIT, moved here in the same orientation,
wires RX and TX to GND and VCC.

### Finding the pads without risking the board

Probing is non-destructive **if you only listen**:

1. Connect GND only.
2. Put the adapter's RX on a candidate pad.
3. Power-cycle the unit and watch for bytes.

Any powered IPQ807x prints a bootloader banner within ~10 s of power-on, so each
attempt is conclusive within one power cycle. Connect TX only once legible text
appears.

---

## 2. Prove the link before you believe the silence

Four checks, each of which has cost a real session. None of them touch the unit.

**`rx` near zero while `tx` climbs ⇒ wiring, not hardware.** Measured once as
`rx 1 B` against `tx 800 B` across a full reboot cycle: 400 menu keystrokes went
out, one byte came back, and the AP booted normally throughout — so neither wire
was actually connected. An adapter that reports *attached* says nothing about the
three jumpers at the AP end. Flipping that connector end-for-end brought the
console up at once.

**A byte rate above ~11.5 KB/s is impossible at 115200 8N1 ⇒ your capture is
lying, not the device.** A wedged recorder replaying a stale buffer produced a
thoroughly convincing init-respawn loop at 490 KB/s — 42× line rate — on an AP
that was not even powered, and emitted 256 junk segments (257 MB) in about 12
minutes. Two cheap corroborations: no banner in the power-on window, and the
flood continued after power was cut. Do the arithmetic before you believe a log.

**A climbing `rx` only proves the board's TX.** Send a bare CR and require a
login banner or a u-boot prompt back before you trust your own TX.

**Run exactly one reader on the tty.** Two readers split the byte stream and
neither copy is a valid log — and it *looks* like a loose wire: captures come
back ~25 % complete with 16–24 byte dropouts, while the printable-byte ratio
still reads 100 % because dropped bytes vanish rather than corrupt. `lsof` misses
the character device; enumerate real FD holders through `/proc/*/fd`.

And the inverse error: **`carrier = 0` plus a silent console is ambiguous.** It is
equally consistent with "unpowered" and with "powered, cable loose, console
unwired". Get one positive signal — a DHCP lease, an HTTP response, a current
draw you trust — before declaring hardware dead.

---

## 3. Which board am I looking at?

**The prompt belongs to the u-boot generation, not to the board.** `IPQ807x# ` is
*not* an ECW336 tell: an EWS377AP-FIT on the same bench printed it 44 times and
`(IPQ) #` not once. Older ap-hk07 notes that quote `(IPQ) #` describe an earlier
u-boot (2.0.0, which prompts `=>`). Do not use the prompt to tell the two boards
apart, and do not write expect patterns that assume either string identifies
hardware.

Use instead, in order of reliability:

| signal | ECW336 | ap-hk07 line |
|---|---|---|
| u-boot banner | `2016.01-ECW336 …` | `2016.01-EWS377AP-FIT …` / `…-ECW230 …` |
| `Platform Name:` | `ap-hk01-c6` | `ap-hk07` |
| DTB `compatible` | `qcom,ipq8074-ap-hk01-c6` | `qcom,ipq8074-ap-hk07` |
| `hw_id` | `01010123` | `0101012B` (FIT) |
| DT `model` string | `IPQ8074/AP-HK07` | `IPQ8074/AP-HK07` — **worthless**, identical |
| `machid` | `0x8010006` | `0x8010006` — identical |

A **config slot name is not a board identity** either: stock ECW336 firmware
boots out of a slot called `config@hk07`, because both vendors ship the same ~25
QSDK reference slots.

For the silicon rather than the board, match `qcom,msm-id` in the FIT config:
`0x156`/`0x185` is the IPQ8072A hk07-class part this board shares, `0x158`/`0x188`
is a different IPQ807x SKU.

---

## 4. A first session, in order

The goal of a first session is a map, not a change. Gather; do not modify.

### Phase 0 — passive boot capture, no keypress

Let it boot untouched with the capture running. Collect:

- the u-boot banner and version string, and `Platform Name:`
- `machid`, `soc_hw_version`
- the DRAM and NAND probe lines (chip ID, size, erase block)
- the partition table u-boot prints
- the kernel's `Creating N MTD partitions` lines — **this is the real MTD map**,
  which the DTS omits
- whether it reaches an `askfirst` prompt → `login:`, and any recovery hints

### Phase 1 — the u-boot console, read-only

Press `4` then CR inside the ~2 s countdown. A bare `4` with no CR does not
select the item. (On older ap-hk07 u-boot 2.0.0 the equivalent is a 5 s "press a
key" at a `=>` prompt.)

```
printenv                 # capture ALL of it — this is the backup you restore from
bdinfo
echo $machid
echo $soc_hw_version
nand info
mtdparts
help | sort              # which recovery verbs this build actually has
```

**Do not** run `env default -a`, `saveenv`, `nand erase` or `nand write` on a
gathering pass.

### Phase 2 — the OS, if a shell is reachable

The console is `askfirst` → `login:`, and on a used unit there is usually no
known password; the ECW cloud line refuses every account over SSH too. If you do
get in, stay read-only:

```
cat /proc/mtd                                   # names + index + size: the single most useful artifact
ls -R /proc/boot_info
fw_printenv                                     # cross-check the u-boot env
ubinfo -a
cat /sys/firmware/devicetree/base/model
dmesg | grep -iE 'mtd|nand|ubi|partition|qcn|art'
```

If there is no shell, Phases 0 and 1 already gave you the map. Don't force it.

### Deliverables, and how to hold them

Keep the full console log, the `printenv` dump, `/proc/mtd`, and a photo of the
header pinout. Then treat all of it as secret: on this board the env is the only
copy of the MAC and serial, and MAC + serial is a **credential** — the controller
pre-shared key derives from them. Encrypt at rest; never attach one to an issue,
a paste bin or a chat.

Feed the `printenv` capture to `ecw336 envcheck` rather than reading it by eye.

---

## 5. The boot menu

| key | what it does |
|---|---|
| `4` + CR | the u-boot CLI — the one you want |
| `2` | **TFTP a known-good rootfs.** The recovery path the ap-hk07 units never had. Does not recover the env. |
| `9` | TFTP-writes the **bootloader**. There is no recovery from a bad write. |
| `e` | **erases the environment** — on this board, permanent identity loss. |

`9` and `e` sit one keystroke from the items you want. Treat them as keys that
are not on the keyboard.

---

## 6. Two things that are easy to get backwards

**Booting is not installing.** A `bootm` out of a TFTP'd image in RAM is
reversible by a power cycle. A `nand write` is not. If the question is "does this
image run on this board", RAM answers it.

**Assume no network recovery until you have proven it.** On the ECW336 the TFTP
path at menu option `2` does exist and has been exercised; the ap-hk07 units
never offered one. Either way, UART is the lifeline — do not take an action whose
only undo is a network feature you have not tested.

---

## 7. The environment, and why order matters

Two invariants cover almost every brick on this platform:

1. **Write the inactive A/B slot**, never the running one. `active_fw` (`0` = FW1,
   `1` = FW2) is the selector; `app_part` is not.
2. **The bootloader env is append-only in practice.** A valid-but-incomplete env
   is what bricks a unit, not a missing variable — so restore identity *before*
   `env save`, and verify with `env load` before a cold boot (full power removal,
   not `reset`).

`setenv active_fw <n>` on its own is RAM-only and a power cycle reverts it. That
cuts both ways: you can test which slot boots without committing anything.

A note on an older claim: desk-era notes for this board described the slot
selector as `0:BOOTCONFIG` / `0:BOOTCONFIG1` plus `setconfig -g 38`. The live
units do not have those partitions at all (`ecw336 mtd` prints the verified
layout) and select with `active_fw`. Where the two disagree, the hardware wins.

---

## 8. Related

- `ecw336 uart` — this page, short form, in the terminal
- `ecw336 recovery` — the way back out, plus the failures that look like hardware
- `ecw336 mtd --backup` — what to dump before you write anything
- [`SAFETY.md`](../SAFETY.md) — the irreversible list
- The ap-hk07 trio (EWS377AP v3 · EWS377-FIT · ECW230v3) has its own tool, with
  the same UART notes aimed at that board:
  <https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools>
