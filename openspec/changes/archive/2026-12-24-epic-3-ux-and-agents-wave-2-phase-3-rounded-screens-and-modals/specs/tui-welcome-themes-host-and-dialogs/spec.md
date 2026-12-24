# Spec Delta

## ADDED Requirements

### Requirement: Rounded frames, soft pills, and semantic switches across Welcome, Themes, Host, and Dialogs
The `Welcome` modal, `[Themes]` browser, `[Host: agy]` tab, and modal `Dialogs` SHALL render all borders with `BorderType::Rounded`, render filter tabs, scope chips, and action buttons as soft pills, render Host badges with rounded glyphs, and render all binary toggles as color-coded semantic switches.

#### Scenario: Rendering Welcome, Themes, Host, and modal Dialogs in the rounded design language
- **WHEN** the user navigates through `Welcome`, `[Themes]`, `[Host: agy]`, `?` Help, `F6` Transfer, `F8` Recovery, Host Force Overwrite, and Quit Guard overlays across supported viewports
- **THEN** every container uses `BorderType::Rounded` (`╭─╮╰─╯`), every filter/scope/action/close control renders as a clickable soft pill with aligned mouse hit rects, Host status badges display `● OK` / `▲ WARN` / `× ERR` (or 1-cell Nerd Font equivalents), and every binary setting renders as a color-coded semantic switch
