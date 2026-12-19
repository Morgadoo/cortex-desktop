## REMOVED Requirements

### Requirement: The voice orb is drawn with CSS
**Reason**: A3 now allows a glass orb.
**Migration**: CSS remains the automatic fallback.

### Requirement: Backdrops are CSS or the user's picture
**Reason**: The owner requested Nebula again.
**Migration**: Existing choices stay unchanged; animation requires explicit selection.

## ADDED Requirements

### Requirement: Voice feedback follows the conversation
Voice mode SHALL draw an accent-coloured WebGL glass orb with light and dark variants, respond to microphone and playback levels, and distinguish listening, thinking, acting, speaking and pause. It SHALL retain the CSS control without WebGL or with reduced motion.

#### Scenario: Acting
- **WHEN** a tool runs during a voice reply
- **THEN** the orb changes from thinking to acting until the tool finishes

#### Scenario: Reduced motion
- **WHEN** the system requests reduced motion
- **THEN** the CSS orb supports the same pause and interrupt actions without a shader

### Requirement: Animated background is opt-in
Appearance SHALL offer Nebula alongside none, CSS presets and a custom picture. It SHALL default animation to off, treat unknown choices as none, draw at most 30 fps and pause when hidden or unfocused.

#### Scenario: A former WebGL backdrop
- **WHEN** only the old `nebula` value is stored
- **THEN** the picker marks None and no shader starts

#### Scenario: Focus returns
- **WHEN** the user returns to a visible window with Animated background selected and full motion enabled
- **THEN** Nebula resumes if WebGL is available
