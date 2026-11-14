# Observ.ing mobile design

The style guide for the iOS and Android apps: principles, tokens, voice and logo rules.
`tokens.json` beside this file holds every value; this file says when to use them.

## What the apps use today

- **Tint.** iOS takes `primary-main` as its accent color
  (`ios/Observing/Assets.xcassets/AccentColor.colorset`). Android maps the tokens onto a
  Material 3 color scheme in `android/app/src/main/kotlin/ing/observ/app/Theme.kt`, used
  where the device has no dynamic color.
- **App icon.** Both are made from `logos/app-icon.svg`: a 1024px PNG in the iOS asset
  catalog, and an adaptive icon on Android (`ic_launcher_foreground.xml` over
  `ic_launcher_background`).
- **Not in the apps yet.** The mark and lockup (add them to each platform when a screen
  shows them), DM Sans, JetBrains Mono, and the colors only custom views need
  (`accent-main`, `iucn-*`, `overlay-*`). The lockup's text is outlines, so Rubik Mono
  One is not bundled; it is under the SIL Open Font License if it is ever needed live.
  The font files `tokens.json` lists are not in this repository.

When a value changes, change `tokens.json` first, then the platform files above.

## About

The Observ.ing mobile apps are the phone apps for Observ.ing, a decentralized platform for
biodiversity observations built on the AT Protocol. They grow out of the website's identity:
the same leaf, a green from the same family, DM Sans for headings. Everything else belongs
to the phone it runs on.

## Principles

- use native OS UI components whenever possible; the app should look like it belongs on the
  OS
- be fun without being trivial
- diverge from the "Claude House Style"; avoid taupe-on-taupe color schemes

What those mean in practice:

- Try the platform's navigation bars, tab bars, lists, sheets, menus, alerts, pickers,
  switches and buttons first. Give them `primary-main` as their tint color and stop there:
  do not restyle their shape, height, font or motion.
- On Android 12 and later, native controls follow the device's dynamic color instead. The
  brand color scheme is the fallback for devices without it.
- Custom views are for what the OS does not have: observation cards, photo grids, the map,
  the camera, taxon and conservation chips, empty states, celebration moments. The tokens
  here are for those.
- Thoughtful animation is ok, even for celebration, but it should never interrupt regular
  usage, e.g. no one should have to wait for animation to get on with what they were doing
- Neutrals are white and leaf-tinted greys. No bone, cream, beige or taupe surfaces, and no
  warm-grey text on a warm-grey ground.

## Using tokens

Color

- Set screens on `background-default`. Put `background-sunken` behind grouped lists and
  cards, and raise custom cards on `background-paper` with `cardShadow-card` or a `divider`
  hairline, not both.
- `primary-main` is the tint for native controls and the fill of primary buttons, the FAB
  and the mark. Label it with `primary-contrastText`. Never set white text on it.
- For green words in custom views (links, active labels) use `primary-text`, not
  `primary-main`.
- Use `primary-soft` for selected chips and rows and for success banners.
- `accent-main` is one small spot per screen at most: a first-of-species badge, a streak, a
  new-item dot. It never means warning.
- Body copy is `text-primary`; secondary lines are `text-secondary`. `text-disabled` is for
  disabled controls and dimmed icons only.
- `iucn-*` are the official Red List colors. Show them only as a status swatch beside the
  category code; never theme or tint them.
- Over photos and the camera use the `overlay-*` tokens with white text. They do not change
  with the theme.

Type

- Text in native controls and running copy is the system font (San Francisco, Roboto) in
  the `subtitle`, `body`, `body2`, `caption` and `fine-print` styles, which line up with the
  OS text styles named in each usage note. Follow the system text-size setting.

- DM Sans is for headings in custom content: `display`, `h1` and `h2`. Never put DM Sans in
  a navigation bar, tab bar, list row or alert.

- Rubik Mono One is for the wordmark only (`wordmark`). It has capitals and one weight, so
  it never sets a heading, a taxon name, a button or a sentence.

- JetBrains Mono (`data`, `code`) is for what someone would copy down: coordinates, counts,
  record URIs.

- Nothing smaller than `fine-print` (11px).

Shape and spacing

- Custom cards are `radius-md`, photo cards `radius-lg`, thumbnails `radius-sm`, custom
  badges and chips `radius-pill`. Native components keep the OS's corners.
- Card padding and the custom screen gutter are `space-2`; sections stack with `space-3`;
  gaps inside a row are `space-1` or `space-1.5`.
- Give every button an icon and a label wherever there is room. Icon-only is for bars and
  controls over photos.

Motion

- Use the OS's own transitions for navigation, sheets and menus.
- Custom press feedback: opacity and scale to 0.97 over 0.15s ease. New content fades in and
  rises 8px over 0.2s ease. Skeletons pulse opacity between 1 and 0.6 on `placeholder`.
- No mascot animation.

Icons

- SF Symbols on iOS, Material Symbols on Android, in the weight the OS pairs with the text
  beside them. No icon set is bundled here.
- In custom views, size icons with `icon-mini`, `icon-row`, `icon-empty` and `icon-hero`,
  and let them inherit the color of the text beside them.

## Using components

There are no components in this system yet. Until there are:

- If the OS has the control, use it, tinted with `primary-main`.
- Build a custom view only for the cases listed under Principles, from the tokens above.
- The easy one to misuse is the button: a custom filled button takes `primary-main` with
  `primary-contrastText`, never white text, and never `primary-main` as a text-button color
  on a light background.

## Voice

- Write to one person as "you".
- Sentence case for buttons, titles and labels: "Add observation", "Log in", "No
  observations yet".
- Keep empty states short and end with a nudge: "No identifications yet. Be the first to
  suggest an ID!" One exclamation mark at most per screen.
- State errors plainly, with what happens next: "You have unsaved changes. If you close now,
  your in-progress data will be lost."
- Say where the data lives in plain words ("Your observations live in your personal data
  server"). Explain protocol terms; never lead with them.
- No emoji in the interface. The mark carries the personality.

## Logo

- The mark is a leaf with a magnifying glass cut out of it: a ring for the lens and a handle
  that drops straight down (`logos/mark.svg`, and `logos/mark-dark.svg` on dark grounds). It
  stands for looking closely at living things.
- It is a magnifier, not an eye. Do not add a highlight, lashes, a lid or a face.
- The wordmark is the name in Rubik Mono One capitals, stacked OBS / ERV. / ING in
  `text-primary`, with the dot after ERV in `primary-main`. It always sits to the right of
  the mark, the block as tall as the leaf: use `logos/lockup.svg` and
  `logos/lockup-dark.svg`, whose text is already outlines. Do not re-set it, reflow it onto
  one line, or use the magnifier ring as the letter O.
- The launcher icon is `logos/app-icon.svg`: the mark in white on a full-bleed
  `primary-main` field. The OS applies the corner mask.
- Use the mark alone where space is tight (navigation bar, 32px and under); use the lockup
  on splash, onboarding and about screens.
- Keep clear space of half the mark's width around the mark or lockup. Do not rotate,
  outline or recolor either outside the palette.
- The website's own leaf-eye mark lives in `observ-ing/core`. Do not ship it in the apps.

## Accessibility

- Guaranteed at 4.5:1 or better in both themes: `text-primary`, `text-secondary` and
  `primary-text` on `background-default`, `background-sunken` and `background-paper`;
  `text-primary` and `primary-text` on `primary-soft`; `primary-contrastText` on
  `primary-main` and `primary-dark`; `accent-contrastText` on `accent-main`; `warning-main`
  and `error-main` on the three backgrounds.
- Not guaranteed: `primary-main` as small text on a light background (3.4:1, fine for icons,
  marks and large text only), `text-disabled` anywhere, `accent-main` and `mapMarker` as
  text.
- The focus ring on custom controls is 2px solid `primary-text`, offset 2px. Native controls
  keep the OS's focus indicator.
- Nothing relies on color alone: warnings and errors carry an icon or a word, IUCN swatches
  carry the category code, selected chips carry a check.
- Custom touch targets are at least `touch-target`; support Dynamic Type and Android font
  scaling; honor Reduce Motion by keeping fades and dropping movement.

## Relation to the website

| | Website | Mobile |
|---|---|---|
| Brand green | `#3a7d44` forest, white label | `primary-main` sprout, ink label |
| Green text | same as the fill | `primary-text` (the website's deep `#1e5631`) |
| Second hue | none | `accent-main` pollen, sparingly |
| Surfaces | bone `#faf6ec`, warm taupe neutrals | white, leaf-tinted greys |
| Type | DM Sans everywhere | system font for UI, DM Sans for headings, Rubik Mono One wordmark |
| Controls | MUI components | native OS components, tinted |
| Mark | flat leaf-eye | fuller leaf with a magnifying glass cut out |
| Unchanged | | status, IUCN, overlay and map colors; JetBrains Mono; the 8px spacing unit |
