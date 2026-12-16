/**
 * The built-in workflows' text as the backend ships it (`chat/automation/workflows.rs →
 * builtins`): name, description and steps of each. Listed here so the string catalog holds them
 * and the interface shows them translated, whole, never through a shorter template ("Read {0}.").
 * `builtin-workflows.test.ts` fails when the backend's text changes and this list does not.
 */
export const BUILTIN_WORKFLOW_TEXT: readonly string[] = [
  'Research brief',
  'Research a topic on the web and write a sourced brief in a canvas.',
  'Split the topic into 3–5 questions worth answering.',
  'Search the web for each question (in parallel with delegate when there are several).',
  'Cross-check the important facts in at least two sources.',
  'Write a brief in a canvas: summary, findings with citations, open questions.',
  'Meeting notes to actions',
  'Turn rough notes or a transcript into decisions, owners and next steps.',
  'Read the notes and list the decisions that were made.',
  'Extract every action item with its owner and due date (ask if an owner is unclear).',
  'Write a short summary email the user can send to attendees.',
  'Review my changes',
  'Review the uncommitted changes in a coding session.',
  'Look at the uncommitted changes in the folder (git diff).',
  'Check each change for bugs, missed edge cases and unclear names.',
  "Run the project's tests or build if there are any.",
  'Report findings by severity, with file and line, and suggested fixes.',
  'Image to video',
  'Design a still, then bring it to life as a short clip.',
  "Write a detailed image prompt from the user's idea (subject, style, light, framing) and make it with generate_image.",
  'Show the image and, if the user wants changes, edit it with generate_image using it as the reference.',
  'Animate the chosen image with generate_video, passing it as the reference and describing the motion and camera.',
  'Write a one-line caption and say where the image and the clip are saved.',
  'Analyze a dataset',
  'Load a CSV or spreadsheet, explore it and chart what matters.',
  'Load the data with run_code and describe its columns, size and gaps.',
  "Compute the summary statistics that answer the user's question.",
  'Make one or two clear charts and save them as images.',
  'Explain the findings in plain language, with the numbers that support them.',
];
