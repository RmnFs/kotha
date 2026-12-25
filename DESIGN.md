# Design system: Kotha

The red and green design, approved on 2026-12-23. It replaces the earlier warm-paper look and the calligraphic K. The approved pictures, the clickable mockup and the decisions behind them are in `../design/`; start with `HANDOFF.md` there.

`src/styles/theme.css` holds every color and the typeface. This file explains how to use them.

## Rules

- **Red means "Kotha is listening" and nothing else.** It is the recording dot, the last bars of the sound wave, the live-text caret, the menu bar icon while recording, and the wave in the logo.
- **Green is for doing.** Main buttons, switches, selected choices, progress and focus outlines.
- **Errors are not red alone.** Use an icon and clear words, with `--color-error`. Delete buttons that need confirming use `--color-danger`.
- **Warnings are pale yellow with dark text**, the same in both themes.
- **Help text is always visible** on the settings pages.
- **Flat.** Color and thin lines separate things. Shadows are only for tooltips, menus, dialogs and pop-up messages.
- **Every color has a light and a dark value.** Never put a hex value in a component.

## Colors

| Token                            | Light                 | Dark      | Used for                           |
| -------------------------------- | --------------------- | --------- | ---------------------------------- |
| `--color-text`                   | `#0f2c22`             | `#eaf4ee` | Text and icons                     |
| `--color-mid-gray`               | `#48655a`             | `#a6bdb2` | Help text                          |
| `--color-background`             | `#ffffff`             | `#10231c` | Page                               |
| `--color-panel`                  | `#e6f2eb`             | `#17362b` | English card, section headers      |
| `--color-control`                | `#e4efe9`             | `#1c382e` | Buttons and segmented controls     |
| `--color-border`                 | `#d3e2da`             | `#264439` | Lines between rows                 |
| `--color-field-border`           | `#6b877b`             | `#6b877b` | Text fields, switches that are off |
| `--color-background-ui`          | `#0b6b4c`             | `#1f7a59` | Main buttons, switches that are on |
| `--color-logo-primary`           | `#0b6b4c`             | `#3fa57d` | Focus outlines, progress, accents  |
| `--color-sidebar`                | `#0a4a38`             | `#07150f` | Sidebar                            |
| `--color-brand`                  | `#0a4a38`             | same      | বাংলা card, app icon               |
| `--color-listening`              | `#d42f3c`             | `#ff5a4f` | Listening only                     |
| `--color-error`                  | `#a3202b`             | `#ffa8a1` | Error text and icons               |
| `--color-danger`                 | `#a3202b`             | same      | "Confirm delete" button            |
| `--color-warning-panel` / `-ink` | `#ffe9b8` / `#3d2a00` | same      | Warnings                           |

## Type

Anek Bangla for both scripts, bundled in `src/assets/fonts/` with its license so it works offline. The root size is 15px. Page titles and section headings are bold; row titles are semibold; help text is regular and smaller.

## Settings pages

- The window opens at 900 × 700 and can shrink to 680 × 570. Check both.
- A page is a `SettingsPage` with `SettingsGroup` sections. Inside it, `SettingContainer` draws a row: title and help on the left, control on the right, a thin line below. Wide controls move below the text when there is little room.
- The main question of a page uses `ChoiceCards`: two or three big choices, each with one line of explanation.
- A page about something that can be ready shows its status beside the title. Only "Ready" is green.
- Choices with two or three short options use `SegmentedControl`. Longer lists use `Dropdown`.
- Text fields use `DraftInput`, which saves when you leave the field or press Return.
- Settings most people never need go in the page's closed **Advanced** part (`AdvancedSection`), and tests and technical values on the Debug page.

## Recording bar

`src/overlay/RecordingOverlay.css`. A 40px-high pill: red dot, EN or BN, sound wave, cancel. The wave goes from green through pale green to red. While working, a green spinner replaces the dot. Notices show a warning triangle and one line of text, at most 248px wide.

## Icons

`../DESIGN_ASSETS.md` explains the logo files and how to regenerate them.

## Words

Short, plain English. Say what a setting does for the person, not how it works. Write "Bangla" in sentences and বাংলা as a heading.
