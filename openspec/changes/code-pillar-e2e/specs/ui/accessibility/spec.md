# Spec Delta: ui/accessibility

## ADDED Requirements

### Requirement: Toasts are readable in every material
A toast's text SHALL meet the contrast of "Text meets WCAG AA contrast" against the surface it is drawn on, in the solid and the glass materials, in both themes, for information and error toasts alike.

#### Scenario: A toast under glass
- **WHEN** the glass material is on and the app shows "Restore point 1 made."
- **THEN** the toast's text has the ordinary text colour on the glass tint, and an error toast the danger colour
