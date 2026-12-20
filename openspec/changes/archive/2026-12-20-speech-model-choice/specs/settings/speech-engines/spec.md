## ADDED Requirements

### Requirement: Choose a local speech model
With local models enabled, built-in speech SHALL offer installed and downloadable multilingual models with size, language and speed guidance, use RAM for automatic selection and share the saved choice between dictation and voice. Whisper SHALL use a European Portuguese prompt for Portuguese and respect explicit language codes.

#### Scenario: Explicit choice
- **WHEN** a person saves an installed Parakeet model and restarts
- **THEN** both voice and dictation use Parakeet locally

#### Scenario: Automatic choice
- **WHEN** no model is selected
- **THEN** Cortex selects an installed model according to RAM or requests a download if none exists

### Requirement: Compare installed speech models
Comparison SHALL keep the recording in memory and run each installed speech model in sequence on the same phrase without contacting providers.

#### Scenario: Compare a recording
- **WHEN** the person stops recording a phrase
- **THEN** each successful row shows text, time, real-time factor and a choice action, and a failure leaves the other results available

### Requirement: Prefer acceleration
Automatic inference SHALL try a compatible GPU with sufficient memory, then NPU, then CPU. Advanced settings SHALL allow a device preference and comparisons SHALL identify each successful model and device pair.

#### Scenario: Accelerator failure
- **WHEN** GPU and NPU initialisation fail
- **THEN** dictation continues on CPU and reports CPU
