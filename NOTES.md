# Hearts port notes

The port's measurement log and known environment quirks. The decompile
source of truth lives with the reference app
(`~/Documents/Craft Anything/ms-hearts/app/MECHANICS.md`); measurement
sources: wine captures of the original mshearts.exe, the person's
Windows 98 SE VM captures (2026-12-03: welcome with the networked
radios, the Game menu's runtime F2 item, the four-topic Help book, the
About and Quote dialogs, the score sheet's crossed-out running totals).

## Wine quirks (environment, not the port)

- **Keyboard**: key events never reach a ported window under wine (mouse
  works; DPI-aware and DPI-off builds tested; a form-level key logger
  proved the handler is never called). F2, F7, F9 and Escape all die. On
  real Windows the kit's keyboard path is proven by the other programs.
  The 98 VM is the definitive keyboard test.
- **Sound**: `PlaySoundW` playback stutters under wine — confirmed by A/B
  against the wine original itself (its own queen-of-spades cue stutters
  the same way; 2026-12-03). The rebuilt cue files are byte-identical to
  mshearts.exe's resources (the heart's odd data chunk carries its RIFF
  pad byte; the header test pins the fields), so the data is not the
  cause. Expect clean sound on real Windows; the 98 VM will tell.

## Interpretations (marked, not measured)

- The Options speed drives the beat between computer plays (Slow 0.22 s,
  Normal 0.07 s, Fast 0.02 s); the original ties the speed to animation
  step counts (FUN_0100584e: 5/15/60 px per step).
- The networked game's "New Game F2" menu item is runtime-inserted (not
  in the resource) and gated on networking; the port enables it because
  Bevel95 ships the networking components. Wired to the same new game as
  the F2 key.
- The welcome dialog opens at (17,63) in the game's client, as both
  captures show; the port stays modal (the original's is not).
- About and Quote carry the four-suits icon; the window and taskbar keep
  the heart. All suits are the port's own drawing.
