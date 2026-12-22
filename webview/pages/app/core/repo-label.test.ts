/** Repository labels never change the stored checkout. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { repoLabel } from './repo-label';

test('only an unambiguous folder match takes precedence over the remote', () => {
  const repo = { name: 'repo', path: 'C:\\work\\repo', remote: 'https://example.org/group/garden.git' };
  const project = { name: 'Greenhouse', icon: 'glyph:book:green', sources: [{ kind: 'folder' as const, target: 'c:/work/Repo/', name: '', added: '' }] };
  assert.deepEqual(repoLabel(repo, [project]), { name: project.name, icon: project.icon });
  assert.deepEqual(repoLabel({ ...repo, id: 'api' }, [{ ...project, repoIds: ['api', 'site'] }]), { name: repo.name, icon: project.icon });
  assert.equal(repoLabel(repo, [project, project]).name, 'garden');
  assert.equal(repoLabel({ ...repo, path: 'C:/work/repo2' }, [project]).name, 'garden');
  assert.equal(repoLabel({ ...repo, remote: 'example.org:group/tools.git/' }, []).name, 'tools');
  assert.equal(repoLabel({ ...repo, remote: null }, []).name, 'repo');
});

test('duplicate labels include just the parent on both path styles', () => {
  const one = { path: 'work/client/site/', name: 'site', remote: null };
  const two = { ...one, path: 'work\\demo\\site' };
  assert.equal(repoLabel(one, [], [one, two]).name, 'client/site');
  assert.equal(repoLabel(two, [], [one, two]).name, 'demo/site');
  assert.equal(repoLabel(one, [], [one]).name, 'site');
});
