## MODIFIED Requirements

### Requirement: Motion can be reduced
When the system asks for reduced motion and Animations is Automático, or the user chooses Reduzidas or Desligadas in Appearance, movement and smooth scrolling SHALL stop: reduced keeps only short fades, off keeps none. Loading indicators SHALL then show a static, readable state, never a frozen frame.

#### Scenario: System preference
- **WHEN** the operating system's reduced-motion preference is on
- **THEN** menus and dialogs appear without animation and scrolling jumps instead of gliding

#### Scenario: A running step with reduced motion
- **WHEN** Animations is Reduzidas and a step runs
- **THEN** its icon and the status dots show still at full readability, not stopped at a random angle or a faint frame
