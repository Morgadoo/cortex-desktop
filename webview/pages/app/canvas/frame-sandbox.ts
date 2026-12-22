/**
 * What the sandboxed frame of a mini app or of an MCP server's interface may do, and whether an
 * app captures the mouse (`app-view.ts`).
 */

/**
 * The frame's `sandbox` attribute. Scripts run, but the page has its own (opaque) origin and no
 * IPC: no `allow-same-origin`, `allow-popups` or `allow-top-navigation`, since the bridge answers
 * only the opaque origin and a new window could carry data to an outside address. An app made in
 * Cortex may also capture the mouse once the person clicks in it; a server's interface may not.
 */
export function sandboxFlags(kind: 'app' | 'view'): string {
  const flags = ['allow-scripts', 'allow-forms', 'allow-modals'];
  if (kind === 'app') flags.push('allow-pointer-lock');
  return flags.join(' ');
}

/** Whether an app's code asks for the mouse (a first-person game). */
export function capturesMouse(code: string): boolean {
  return code.includes('requestPointerLock');
}
