# Toward Bevy UI primitives

Goal (from Eden): Flux and Bevy Native UIs should be built from Bevy UI's own
components wherever Bevy has one, so the same UI works in a game (drawn by
Bevy) and as a native page (drawn by Bevy Native as real web elements). New
Flux / Bevy Native components are only for things Bevy has no equivalent for.

## Where things stand (December 2026)

- The workspace is on **Bevy 0.16**. Its UI has `Node`, `Text`, `ImageNode`,
  `Button`/`Interaction`, scrolling and styling, but no text input, checkbox,
  radio, slider or dropdown.
- Flux defines its own elements (`Control`, `Container`, `HList`/`VList`,
  `InputField`, `TextButton`, …). Bevy Native's **web** backend renders them as
  DOM elements. Its **desktop** backends (Linux, Windows, macOS) are stubs, and
  Flux does not draw its elements through Bevy UI, so a Flux text field has no
  desktop rendering at all today.
- `InputField { multiline }` (added for the Heartseed app) renders as a
  `<textarea>` on the web.

## What newer Bevy releases provide

From the bevy.org release notes:

| Release | Adds |
| --- | --- |
| 0.17 | Headless `bevy_ui_widgets` (experimental): `Button`, `Checkbox`, `RadioButton`/`RadioGroup`, `Slider`, `Scrollbar`. |
| 0.18 | `Popover` and `MenuPopup` (a headless dropdown menu). |
| 0.19 | `EditableText`: built-in text entry, multi-line with wrapping and scrolling, `max_characters`, `EditableTextFilter`. Placeholder, undo/redo and password masking were not implemented yet. Widgets no longer experimental; `Core*` prefixes dropped. |
| 0.20 | Latest stable (October 2026); Feathers adds dropdown selection. |

## Mapping

| Flux today | Bevy primitive | Bevy Native web rendering |
| --- | --- | --- |
| `TextButton` / on_click | `Button` + `Interaction` (0.16) | `<button>` |
| label | `Text` (0.16) | `<p>` / `<span>` |
| `InputField` | `EditableText` (0.19) | `<input>`, or `<textarea>` when multi-line |
| password field | `EditableText` + a Flux `Password` marker (Bevy has no masking yet) | `<input type=password>` |
| placeholder | Flux `Placeholder` component (none in Bevy yet) | `placeholder` attribute |
| check toggle | `Checkbox` (0.17) | `<input type=checkbox>` |
| choice | `RadioGroup` (0.17) / `MenuPopup` (0.18) | radio inputs / `<select>` |
| scrolling list | `ScrollPosition`, `Scrollbar` | CSS overflow |

## Suggested order

1. **Now, on 0.16:** make Flux builders also insert the Bevy components that
   already exist (`Button`, `Interaction`, `Text`, `Node`) alongside Flux's
   own, and teach the web backend to read those. No upgrade needed; game
   rendering of buttons and labels comes for free.
2. **Upgrade Bevy** to 0.19 or later. This is the step that unlocks
   `EditableText`, `Checkbox`, `RadioGroup` and `MenuPopup`. It touches every
   crate and platform (including the Dollhouse game and the ESP build), so it
   is Eden's call and is not started.
3. **After the upgrade:** replace `InputField` with `EditableText` plus small
   Flux components for what Bevy lacks (placeholder, password, submit), keeping
   `InputField` as a thin compatibility layer while callers move over. Desktop
   multi-line text then comes from Bevy itself instead of a new desktop
   renderer.
