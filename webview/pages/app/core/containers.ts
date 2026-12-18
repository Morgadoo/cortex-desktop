/**
 * The Ligação "Podman / Docker" as words (roadmap R6.1, report 07 §7 F0): the engine, its
 * state, and the one next step. The backend detects and decides the step
 * (`cortex-machines`'s `status.rs`); this only phrases it, so it is tested without a window.
 */
import type { ContainersStatus, Engine, NextStep, Preference, State, Via } from './generated/ipc';

export const ENGINE: Record<Engine, string> = { podman: 'Podman', docker: 'Docker' };

/** The badge next to the title. */
export const STATE: Record<State, { label: string; tone: 'success' | 'warning' | 'danger' }> = {
  ready: { label: 'Ready', tone: 'success' },
  notRunning: { label: 'Not running', tone: 'warning' },
  notInstalled: { label: 'Not installed', tone: 'danger' },
};

export const VIA: Record<Via, string> = {
  socket: 'Its socket',
  cli: 'Its command',
  host: 'The host’s command (from a Flatpak or toolbox)',
};

/** The next step: one sentence, and the command it names, to copy. */
export const NEXT_STEP: Record<NextStep, { text: string; command?: string }> = {
  verify: { text: 'Nothing to do. Press Verify to check again.' },
  startDockerService: { text: 'Docker is installed but not running. Start it with this command, then press Verify:', command: 'sudo systemctl start docker' },
  openDockerDesktop: { text: 'Docker is installed but not running. Open Docker Desktop, then press Verify.' },
  startPodmanMachine: { text: 'Podman’s machine is stopped. Start it with this command, then press Verify:', command: 'podman machine start' },
  startPodmanSocket: { text: 'Podman’s socket does not answer. Turn it on with this command, then press Verify:', command: 'systemctl --user enable --now podman.socket' },
  joinDockerGroup: { text: 'Docker is running, but your user may not use it. Add yourself to the docker group with this command, then sign out and back in:', command: 'sudo usermod -aG docker $USER' },
  installLinux: { text: 'Install Podman with your system’s package manager (for example sudo dnf install podman or sudo apt install podman), then press Verify.' },
  installMacos: { text: 'Install Podman Desktop from podman.io (or run brew install podman), then press Verify.' },
  installWindows: { text: 'Install Podman Desktop from podman.io, which sets up WSL2 for you, then press Verify.' },
  flatpakAccess: {
    text: 'This app runs as a Flatpak and cannot see Podman. Give it Podman’s socket with this command, then press Verify:',
    command: 'flatpak override --user --filesystem=xdg-run/podman io.github.morgadoo.cortex-desktop',
  },
};

export const PREFERENCE: Record<Preference, string> = {
  auto: 'Automatic (Podman first)',
  podman: 'Podman',
  docker: 'Docker',
};

/** The card's heading line: the engine and its version, or that none was found. */
export function engineLine(s: ContainersStatus): string {
  if (!s.engine) return 'No container engine found';
  const name = ENGINE[s.engine];
  return s.version ? `${name} ${s.version}` : name;
}

/**
 * The facts under the heading, as label and value. Rootless, how it was reached and the socket's
 * path are for programmers: none with advanced options off (UX audit M3).
 */
export function facts(s: ContainersStatus, advanced = true): [string, string][] {
  if (!advanced) return [];
  const out: [string, string][] = [];
  if (s.state === 'ready' && s.rootless !== null) out.push(['Rootless', s.rootless ? 'Yes' : 'No']);
  if (s.via) out.push(['Reached through', VIA[s.via]]);
  if (s.socket) out.push(['Socket', s.socket]);
  return out;
}
