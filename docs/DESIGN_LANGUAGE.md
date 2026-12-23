# Subtitler design language

The look approved on 2026-12-23. New work should stay inside it. Every colour, shadow and
size that is shared lives at the top of `src/app.css`, for light and dark.

## The knobs

These are likely to be tuned, so each is one variable in `src/app.css`:

| Variable | What it changes |
| --- | --- |
| `--font` | All interface text. Segoe UI, the Windows system font, on trial since 2026-12-23. The drawings used Archivo (npm `@fontsource-variable/archivo`): to go back, install it, import it in `main.ts` and put it first in the list. |
| `--gap` | Space between and around the panels. |
| `--radius`, `--radius-small` | Corners of panels, and of buttons and fields. |
| `--inset-body` | Space inside panels and dialogs. |

`SPECTROGRAM_ON_TOP` in `Timeline.svelte` swaps the spectrogram and the sound wave.
The fonts of the subtitles themselves have nothing to do with any of this.

## Rules

- **Nothing explains itself.** No hints, counts or instructions on screen. Icon buttons have a name
  in `aria-label` and `title`, with the key in brackets. Facts such as the frame rate are only in the
  status bar.
- **One orange button on a screen**, for what the screen is for. Orange is also play, the playhead and
  the time.
- **Violet** is structure and selection. **Aqua** is clips. No blue. The band on top is violet, lilac,
  orange, aqua, in that order.
- **One typeface**, 400 to 700. No monospace, no capitals, no wide tracking. Numbers are tabular.
- **Times are in frames**: `MM:SS:FF`, with hours when there are any and always in the big display.
- **Quiet around the content.** Panels are raised off a darker ground and fields are sunken, but all
  else is flat: buttons, headers, chips and the blocks on the timeline. No gloss, no glow.
- **Few sizes.** Space is 12 px inside panels and between groups, 6 px between controls. Corners are 6 px
  for panels and cards, 4 px for the rest. Buttons and fields are 30 px high, 26 px in headers and tool
  strips; the exceptions are Play (34) and In and Out (52). Text is 12, 13 or 14 px, and 17 for the
  timecode; weights are 400, 600 and 700. Table rows are 36 px, choice cards 40.
- **Two states.** Selected is a flat `--selected` with a violet border. Switched on is flat violet.

## Parts

- `.panel` is a raised surface with a 40 px header. The one last clicked, or reached with the
  keyboard, has a violet outline; no other has. `.panel.main` is where each screen starts.
- `.btn` with `.icon`, `.small`, `.primary` (orange), `.on` or `.selected`. `.bare` is an icon
  without a button around it. `.card` is a choice with a radio button.
- `.field` is a sunken box; `.inline` looks like text until it is touched.
- `Cell.svelte` is a value in a table: text until it is double-clicked.
- `.columns` with `.head` and `.row` is a table; the panel sets `--columns`.
- `Icon.svelte` has every icon. `Chip.svelte` is a speaker's number on their colour.
- `lib/speaker-colors.ts` turns a speaker's colour into the bright one for dark and the pastel for light.
  The colour in the project stays as it is, because it also outlines their subtitles.

## Timeline

Ruler, clips, spectrogram, sound wave, then a 44 px track for each speaker. On Clips there are no
tracks and the timeline is higher, because the sound is the work there. The spectrogram gets 72% of the
room for the sound, in colour on black in both schemes. Dragging the top edge changes the height. Blocks
are flat, with a 5 px darker band
on top and a grip at each end. The selected one has a 2 px rim. While dragging, a dashed outline stays
behind and a tag shows the change in frames. The playhead is a line with a triangle, never a square.

## States

Hover is a little lighter. Pressed is darker, moved down 1 px. Disabled is 45%
opaque. Keyboard focus is a violet outline. Only colour and shadow change gradually, in 0.1 s.
