const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');

const TRUSTED_ASSOCIATIONS = new Set(['OWNER', 'MEMBER', 'COLLABORATOR']);
const NEEDS_DECISION = 'status: needs decision';
const WAITING_ON_AUTHOR = 'status: waiting on author';
const VOUCHED = 'vouched';

// The workflow checks out main, so a pull request can't add its own author to the list.
function isVouched(login) {
  return readFileSync(resolve(__dirname, '../vouched.txt'), 'utf8')
    .split('\n')
    .map(line => line.trim().toLowerCase())
    .includes(login.toLowerCase());
}

function kindLabel(body) {
  const kind = body?.replace(/<!--[\s\S]*?-->/g, '')
    .split(/^#{1,3}[ \t]+/m)
    .find(section => /^Kind[ \t]*\r?\n/.test(section));
  if (/^- \[[xX]\] Fix:/m.test(kind ?? '')) return 'bug';
  if (/^- \[[xX]\] New or changed:/m.test(kind ?? '')) return 'enhancement';
}

module.exports = async ({ github, context }) => {
  const { action, changes, pull_request: pull, sender } = context.payload;
  const kind = kindLabel(pull.body);
  const add = kind ? [kind] : [];
  const remove = [];

  if (isVouched(pull.user.login)) add.push(VOUCHED);
  if (action === 'opened' && kind !== 'bug' && !TRUSTED_ASSOCIATIONS.has(pull.author_association)) {
    add.push(NEEDS_DECISION);
  }
  if (action === 'synchronize' && sender.id === pull.user.id) {
    remove.push(WAITING_ON_AUTHOR);
  }
  // Only clear a kind label when the corresponding box changes or is unchecked.
  if (action === 'edited') {
    const previousKind = kindLabel(changes?.body?.from);
    if (previousKind && previousKind !== kind) remove.push(previousKind);
  }
  if (!add.length && !remove.length) return;

  const issue = { ...context.repo, issue_number: pull.number };
  const { data: labels } = await github.rest.issues.listLabelsOnIssue({ ...issue, per_page: 100 });
  const current = new Set(labels.map(({ name }) => name));
  const missing = add.filter(name => !current.has(name));
  if (missing.length) {
    await github.rest.issues.addLabels({ ...issue, labels: missing });
  }
  for (const name of remove) {
    if (current.has(name)) await github.rest.issues.removeLabel({ ...issue, name });
  }
};
