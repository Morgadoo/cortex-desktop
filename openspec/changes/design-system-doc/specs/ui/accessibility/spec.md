# Spec Delta

## ADDED Requirements

### Requirement: Shared fields expose their labels and hints
The interface SHALL associate the visible field label with its native control and expose the hint as a description without discarding existing descriptions or names. A composite field SHALL name the group without relabelling individual controls.

#### Scenario: Two settings use the same label
- **WHEN** a person activates the second label
- **THEN** only the second control receives the native label action and its description includes its own hint

### Requirement: Shared tab strips support keyboard navigation
Each shared tab strip SHALL provide one tab stop, expose selection, support directional arrows in visual order and Home and End, and retain focus after activation and redraw.

#### Scenario: Keyboard navigation in Arabic
- **WHEN** focus is on a middle tab in a right-to-left strip and the person presses Left
- **THEN** focus moves to the adjacent tab on the left and the selected tab and visible panel agree after activation

#### Scenario: Leaving the strip
- **WHEN** the person presses Tab from the selected tab
- **THEN** focus leaves the strip instead of visiting each remaining tab
