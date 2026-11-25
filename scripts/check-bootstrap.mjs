import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const read = path => readFileSync(resolve(root, path), 'utf8');
const exists = path => existsSync(resolve(root, path));
const config = JSON.parse(read('opencode.jsonc'));
assert.equal(config.default_agent, 'orchestrator');
assert.ok(config.permissions.length && config.policies.length);
const spec = readFileSync(resolve(root, 'docs/spec/product-spec.md'));
const hash = createHash('sha256').update(spec).digest('hex');
assert.equal(hash, read('docs/spec/SHA256.txt').trim().split(/\s+/)[0], 'Original spec hash mismatch');
const backlog = JSON.parse(read('docs/backlog.json')).tasks;
const tasks = new Map(backlog.map(t => [t.id, t]));
assert.equal(tasks.size, backlog.length, 'Duplicate task ID');
const matrix = read('docs/acceptance-matrix.md');
const sourceIds = [...spec.toString('utf8').matchAll(/^\| (AT-\d{2}) \|/gm)].map(m => m[1]);
const matrixIds = [...matrix.matchAll(/^\| (AT-\d{2}) \|/gm)].map(m => m[1]);
assert.equal(sourceIds.length, 40);
assert.deepEqual(matrixIds, sourceIds);
const seen = new Set();
const visiting = new Set();
function visit(id) {
  assert.ok(tasks.has(id), `Unknown dependency ${id}`);
  assert.ok(!visiting.has(id), `Dependency cycle at ${id}`);
  if (seen.has(id)) return;
  visiting.add(id);
  for (const dep of tasks.get(id).depends_on) visit(dep);
  visiting.delete(id);
  seen.add(id);
}
for (const task of backlog) {
  assert.match(task.id, /^S[0-7]-\d{3}$/);
  for (const file of ['spec.md', 'plan.md', 'progress.md', 'verification.md']) {
    assert.ok(exists(`docs/tasks/${task.id}/${file}`), `${task.id}/${file} missing`);
  }
  for (const id of task.acceptance) assert.ok(sourceIds.includes(id), `Unknown AT ${id}`);
  visit(task.id);
}
assert.deepEqual(backlog.filter(t => t.depends_on.length === 0).map(t => t.id), ['S0-001']);
const agents = readdirSync(resolve(root, '.opencode/agents')).filter(x => x.endsWith('.md'));
for (const id of ['orchestrator', 'architect', 'developer', 'qa', 'reviewer', 'spec-auditor', 'rules-researcher']) {
  assert.ok(agents.includes(`${id}.md`));
  assert.match(read(`.opencode/agents/${id}.md`), /^---\n[\s\S]*?\n---\n/);
}
const commands = readdirSync(resolve(root, '.opencode/commands')).filter(x => x.endsWith('.md'));
for (const id of ['init-project', 'analyze', 'implement', 'audit', 'review', 'resume', 'fix', 'status']) {
  assert.ok(commands.includes(`${id}.md`));
  assert.match(read(`.opencode/commands/${id}.md`), /\nagent: orchestrator\n/);
}
const skills = readdirSync(resolve(root, '.opencode/skills'), { withFileTypes: true }).filter(x => x.isDirectory());
for (const skill of skills) assert.ok(exists(`.opencode/skills/${skill.name}/SKILL.md`));
console.log(`PASS: original spec hash, ${tasks.size} tasks, ${matrixIds.length} acceptance IDs, ${agents.length} custom agents, ${commands.length} commands, ${skills.length} skills.`);
console.log('Scope: static starter-kit validation only; no OpenCode runtime, build, game rules or acceptance tests executed.');
