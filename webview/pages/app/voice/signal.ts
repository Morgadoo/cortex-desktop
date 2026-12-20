/** Check the first live take without discarding the start of the question. */
export function inputCheck(silent: () => void) {
  const timer = setTimeout(silent, 3000);
  const stop = () => clearTimeout(timer);
  return {
    stop,
    signal(level: number) {
      if (level <= 0.01) return false;
      stop();
      return true;
    },
  };
}
