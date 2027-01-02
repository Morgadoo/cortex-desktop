/** One cache per row container. Snapshot scalar inputs so in-place edits are visible too. */
export class KeyedRows {
  private entries = new Map<string, { fields: readonly unknown[]; node: HTMLElement }>();

  update<T>(parent: HTMLElement, rows: T[], describe: (row: T) => { key: string; fields: readonly unknown[]; render: () => HTMLElement }) {
    const next = new Map<string, { fields: readonly unknown[]; node: HTMLElement }>();
    const active = parent.ownerDocument.activeElement;
    let restore: HTMLElement | null = null;
    for (const row of rows) {
      const { key, fields, render } = describe(row);
      const old = this.entries.get(key);
      const same = old && fields.length === old.fields.length && fields.every((value, i) => value === old.fields[i]);
      const entry = same ? old : { fields, node: render() };
      if (active && old?.node.contains(active)) {
        restore = entry.node.contains(active) ? (active as HTMLElement) : active === old.node ? entry.node : entry.node.querySelector('button');
      }
      next.set(key, entry);
    }
    for (const [key, entry] of this.entries) if (next.get(key) !== entry) entry.node.remove();
    let cursor = parent.firstChild;
    for (const { node } of next.values()) {
      if (node !== cursor) parent.insertBefore(node, cursor);
      else cursor = node.nextSibling;
    }
    this.entries = next;
    if (restore && restore !== parent.ownerDocument.activeElement) restore.focus({ preventScroll: true });
  }
}
