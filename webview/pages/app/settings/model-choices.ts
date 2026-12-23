/** Keep manual model IDs when selecting additional models from a gateway. */
import type { LocalModel } from './local-models';

export function modelIds(text: string): string[] {
  return [
    ...new Set(
      text
        .split(',')
        .map((id) => id.trim())
        .filter(Boolean)
    ),
  ];
}

export function catalogueGroups(list: LocalModel[], recommended: Set<string>, query: string) {
  const search = query.trim().toLowerCase();
  const groups = new Map<LocalModel['kind'] | 'recommended', LocalModel[]>();
  for (const model of list) {
    if (!`${model.name} ${model.id} ${model.note}`.toLowerCase().includes(search)) continue;
    const category = recommended.has(model.id) ? 'recommended' : model.kind;
    const group = groups.get(category) ?? [];
    group.push(model);
    groups.set(category, group);
  }
  return groups;
}

export function toggleModel(text: string, id: string, checked: boolean): string {
  const ids = new Set(modelIds(text));
  if (checked) ids.add(id);
  else ids.delete(id);
  return [...ids].join(', ');
}
