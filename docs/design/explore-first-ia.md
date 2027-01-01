# Explore-first IA

Mockups: [Explore-first IA canvas](https://claude.ai/artifact/RyoMVMT6GGhLTT41TdsRa9) (iOS row
on top, Android row below; open an artboard and press Play to click through). The mockups are
HTML approximations: use the native controls named here, not the mockups' shapes.

## Summary

The tab bar goes away. Explore is the only root screen. Everything else is reached from it:

- The upload queue is a sheet, opened from a button that only exists while drafts exist.
- Account is a sheet, opened from an avatar button.
- Your own observations are a filter on Explore ("Yours"), not a separate screen.
- Adding an observation is a "+" button on Explore.

## Layout

### Top row

| Position | Item | Notes |
| --- | --- | --- |
| Leading | Queue button, "3 to upload" | Only while drafts exist. Opens the queue sheet. |
| Trailing | Filters | Opens the Filters sheet. Shows as active only for taxon and date filters. |
| Trailing | Avatar | Opens the Account sheet. A generic person icon when signed out. |

### Bottom row

| Position | Item | Notes |
| --- | --- | --- |
| Leading | Grid / List / Map switch | Grid is the default. Grid size is chosen by pinching the grid or in Account. |
| Leading | All / Yours | Signed in only. Same setting as the Filters sheet's Observer option. |
| Trailing | "+" | Opens the existing Add menu: take photo, choose photos, no photo. |

On the map, "Search this area" stays centered below the top row. List rows scroll under both
rows.

## Native controls

### iOS (SwiftUI, iOS 26)

- Top row: toolbar items in `.topBarLeading` (queue) and `.topBarTrailing` (Filters, avatar).
  Use the system's glass and scroll edge effect; don't add custom backgrounds.
- Bottom row: `.bottomBar` toolbar items in three groups: the segmented `Picker` for Grid/List/Map
  (icons only), a pop-up `Menu` naming whose observations are shown ("All" or "Yours", with an
  inline `Picker` that checks the current one), and "+" on the trailing side. The menu's label
  turns the accent color while "Yours" is chosen; a button-style `Toggle` had no selected
  state that looked native in a toolbar.
- Keep symbols plain (no circled variants) and monochrome.
- Queue, Account and Filters are `.sheet`s with their own `NavigationStack`.

The HIG asks for at most about three groups per toolbar and for text-labeled items (like
"Yours") to stay separate from symbol items. The bottom row is at that limit, so Grid is a
segment in the existing `Picker`, not a fourth group.

### Android (Compose, Material 3)

- Bottom: a floating toolbar holding Grid, List and Map as icon toggle buttons, an elevated button
  beside it naming whose observations are shown ("All" or "Yours", with a drop-down arrow), and
  a `FloatingActionButton` for "+" at the trailing end. The All / Yours button opens a grouped
  menu (`DropdownMenuPopup`, `SelectableDropdownMenuItem`) that marks the current choice, as on
  iOS; it fills with the primary color while "Yours" is chosen. A toggle named only "Yours"
  left the other state implied, and a connected button group showing both choices won't fit a
  360dp-wide phone beside Grid, List and Map.
  No square buttons inside the floating toolbar.
- Top: the queue as a tonal button, Filters as an icon button, the avatar. Material 3 places
  floating toolbars at the bottom, so these float as separate buttons.
- Queue, Account and Filters are `ModalBottomSheet`s.
- Native controls follow dynamic color on Android 12 and later; the brand colors are the
  fallback.

## Behavior

- **Queue button:** visible while `drafts` is non-empty; hidden otherwise, with nothing else
  shifting. Its count matches what the sheet lists.
- **Queue sheet:** lists drafts with their status (uploading, waiting, needs a location, failed)
  and a "Try uploading now" action. It closes itself when the last upload finishes.
- **Yours:** filters Explore, list and map, to the signed-in user's observations. Turning it on
  or off updates the Filters sheet's Observer option, and the reverse. It persists like the
  other filters.
- **Signed out:** no All / Yours control and no Observer option. The avatar opens the sign-in form
  in the Account sheet.
- **Account sheet:** profile, sign out, and, while any observations haven't uploaded, how many
  and what they're waiting for. "Your observations" is no longer listed here.
- **Offline:** unchanged from today.

## Decisions still open

- **What the queue counts.** Today the tab badge counts every draft, including ones still being
  edited (`core.view.drafts.count`), while the upload hint counts only queued and uploading
  ones. Recommendation: count every draft, so a started draft can't get lost.
- **Where editing a draft happens.** Today `DraftEditor` is pushed in the Observations
  navigation stack. Recommendation: push it inside the queue sheet's `NavigationStack`, and for
  a new observation from "+", present the editor the same way.

## Out of scope

- An Android "Yours on" screen and an Android Filters sheet (they follow the iOS ones).
- Large text sizes: the bottom row has room at default sizes on a 390-point-wide phone, but
  needs a check at the largest Dynamic Type and font scale settings.

## Work, in order

1. **Shared core.** `Filters` in `shared/src/model.rs` has only `taxon`, `start_date` and
   `end_date`. Add an observer option and support querying Explore by observer. Today your
   observations come from a separate list (`mine`), loaded by its own event in
   `shared/src/app.rs`. Decide whether `mine` stays for anything else once Explore can filter.
2. **iOS.**
   - `ObservingApp.swift`: replace the `TabView` in `RootView` with `ExploreView`.
   - `ExploreView.swift`: the toolbars above, plus the queue, Account and Filters sheets.
   - `ObservationsView.swift`: the "On this device" section of `MyObservationsView` becomes
     the queue sheet; its Add menu, camera and photo picker code moves to "+". `DraftEditor`,
     `DraftRow` and `TaxonSearch` stay.
   - `AccountView.swift`: shown as a sheet.
3. **Android.** The same changes across `ObservingApp.kt`, `Explore.kt`, `Observations.kt` and
   `Account.kt`. The Android navigation code hasn't been reviewed for this plan yet.

## Done when

- The app launches to Explore, with no tab bar.
- The queue button appears only while drafts exist, and the queue sheet closes after the last
  upload.
- "Yours" and the Filters sheet's Observer option stay in sync, on list and map.
- Account works signed in and signed out, as a sheet.
- Adding an observation works from both list and map.
- Offline behavior is unchanged.
