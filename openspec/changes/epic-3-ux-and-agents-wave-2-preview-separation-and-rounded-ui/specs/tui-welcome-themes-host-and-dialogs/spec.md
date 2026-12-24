# Spec Delta

## ADDED Requirements

### Requirement: Rounded frames, soft pills, and semantic switches across Welcome, Themes, Host, and Dialogs
The `Welcome` modal, `[Themes]` browser, `[Host: agy]` tab, and modal `Dialogs` (Import/Export, `F8` Corrupt Recovery, Unsaved Changes Quit Guard, and `?` Help) SHALL render all borders with `BorderType::Rounded`, render filter tabs, scope chips, and action buttons as soft pills, and render binary toggles (`Drag & Drop`, `Don't Show Again`, `Theme BG`, `Stack Default`, and Welcome hook toggles) as color-coded semantic switches.

#### Scenario: Rendering Welcome, Themes, Host, and modal Dialogs in the rounded design language
- **WHEN** the user navigates through `Welcome`, `[Themes]`, `[Host: agy]`, `?` Help, `F6` Transfer, `F8` Recovery, and Quit Guard overlays
- **THEN** every container uses `BorderType::Rounded`, every filter/scope/action control renders as a clickable soft pill with aligned mouse hit rects, and every binary setting renders as a color-coded semantic switch
