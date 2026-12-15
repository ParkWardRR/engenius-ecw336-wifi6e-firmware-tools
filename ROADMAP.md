# Roadmap

What this tool is for, what it does today, and what it would take to do more.
Dates are when something was verified on hardware, not when it was planned.

The organising principle: **`ecw336` reads things and tells you what they are.**
It does not touch devices. Anything that would make it write to an AP has to earn
that place, and so far nothing has.

---

## Shipped

### v0.2.0 — console knowledge (2026-12-14)

- `ecw336 uart`: 3.3 V hookup at 115200 8N1, the per-board header pinouts (this
  board's is mirrored relative to the EWS377-FIT's), listen-only pad probing, the
  four checks that separate a wiring fault from a lying capture from a dead
  board, board identification, and a read-only three-phase first session.
- [`docs/UART.md`](docs/UART.md) as the long form; `recovery` trimmed to the way
  back out.
- Corrected a v0.1.0 claim: `IPQ807x# ` is a u-boot-generation string, not an
  ECW336 tell. A test now keeps the prompt out of the recovery text entirely.
- README rewritten to lead with what the tool does.

### v0.1.0 — the split (2026-12-14)

`inspect` · `envcheck` · `mtd` · `recovery` · `serial`/`snextra`/`check` ·
`verify-ubi` · `board`, carved out of
[Pelegrún](https://github.com/ParkWardRR/pelegrun-engenius-ews377-ecw230-firmware-tools)
because the ECW336 is a different board (`ap-hk01-c6`) that merely looks like the
`ap-hk07` trio.

### v0.3.0 — Raspberry Pi OS out of the box

A Pi is the natural machine for this work: it is what is already sitting next to
the bench with a USB-TTL adapter in it. So the release now carries **static musl
builds for every Raspberry Pi OS image**, which run unmodified on bullseye,
bookworm and trixie — no glibc version to match, nothing to install:

| image | asset |
|---|---|
| 64-bit (Pi 3/4/5, Zero 2 W) | `ecw336-aarch64-unknown-linux-musl` |
| 32-bit (Pi 2–5) | `ecw336-armv7-unknown-linux-musleabihf` |
| 32-bit (Pi 1, Zero, Zero W) | `ecw336-arm-unknown-linux-musleabihf` |

Also fixed as part of this: piping output into `head` or `less` used to panic
with an EPIPE write error instead of exiting quietly.

---

## Next

Ordered by how much bench time each would save, not by how interesting it is.

### 1. Read a NAND dump, not just a `printenv`

`envcheck` reads text you pasted out of a console. The partitions it talks about
are dumps you already have: `0:APPSBLENV` is a 512 K blob with a CRC32 and
NUL-separated `key=value` pairs. Parsing that directly would let the tool verify
a backup is *restorable* before you rely on it — today you can only verify that
the text you captured looks complete.

Wants: `ecw336 env <appsblenv.bin>` (parse + CRC check), and `ecw336 env --diff
<a.bin> <b.bin>` for before/after a change.

### 2. UBI volume listing from a raw dump

`verify-ubi` understands a `factory.ubi` image. It does not understand a dump of
a live `rootfs` partition — different layout, erase counters and all. A reader
for that would answer "did the slot I wrote actually take" from a dump instead of
from the unit's own `ubinfo`.

### 3. Generate the TFTP recovery plan

Boot-menu option `2` is the recovery path this board has and the ap-hk07 units
don't. The tool documents it in prose; it could print the exact server address,
filename and `setenv` lines for a given image and host, which is the part people
get wrong at 1 a.m.

### 4. A `uart --capture` checklist mode

`ecw336 uart` prints the session. It could also take the log you captured and
tell you what is missing from it — no banner, no `Creating N MTD partitions`, a
byte rate that is arithmetically impossible — which is exactly the review a tired
person skips.

### 5. Second-source the mirrored pinout

The ECW336 header's silkscreen was never photographed with the pin letters
legible; `uart` says "mirrored relative to the FIT, verify by probing" because
that is all that is honestly known. One good photograph retires a caveat that
every reader currently has to carry.

---

## Not planned

- **A `rehead` command.** `291` is the only SKU on `ap-hk01-c6`, so there is
  nothing to re-head to. See the README section of the same name.
- **Flashing, network access, device discovery.** The write procedures this tool
  describes are yours to run over a console you control. A tool that can write is
  a tool that can brick, and the brick stories in `SAFETY.md` are the reason this
  one can't.
- **Making the private bench repo public.** The ECW336 work also lives in a
  private repo with fleet-specific material and device identifiers in its
  history. Material moves here by being rewritten, never by flipping a switch.
- **A GUI.** The TUI in Pelegrún exists because a cross-flash is a procedure with
  steps. Reading a header is not.

---

## Known gaps

- **No CI.** Releases are built by hand (`scripts/dist.sh`, plus a Mac for the
  two Mach-O targets) and tested by hand. Nothing stops a tagged release from
  shipping an asset nobody ran. A minimal workflow that builds the matrix and
  runs `cargo test` on every push is the obvious fix and has not been written.
- **The 32-bit Pi binaries were tested under qemu-user**, not on a physical Pi 1
  or Zero. The 64-bit one is verified on a Pi 5 running trixie.
- **One synthetic fixture.** `tests/testdata/ecw336-printenv.txt` is
  hand-written, because a real capture is identity material. Everything it
  asserts about shape is real; the values are not.
