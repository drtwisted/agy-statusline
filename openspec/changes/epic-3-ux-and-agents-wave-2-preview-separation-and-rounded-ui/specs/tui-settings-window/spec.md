# Spec Delta

## ADDED Requirements

### Requirement: Rounded Settings modal frame and color-coded semantic switches
The Settings overlay SHALL frame its window using `BorderType::Rounded` (`╭─╮╰─╯`) with a soft pill `( × Close )` control, soft `── Section ──` headers, `‹ ›` value steppers, and color-coded semantic switches for every binary preference and global toggle (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`, `use_theme_bg`, `global_bold`, `minimalist`, `inherit_colors`).

#### Scenario: Rendering Settings overlay with rounded borders and color-coded switches
- **WHEN** the user opens the Settings window via `,` or clicking `Settings`
- **THEN** the modal border uses rounded corners, the top-right close control renders as a clickable soft pill, and all binary preferences and global toggles render as color-coded ON/OFF switches with working keyboard and mouse interaction
