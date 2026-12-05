// Gives a pull request one size label from the lines it adds and removes.
// Run by .github/workflows/pr-labels.yml through actions/github-script.

const SIZES = [
  ['size: XS', 10],
  ['size: S', 50],
  ['size: M', 200],
  ['size: L', 500],
  ['size: XL', 1000],
  ['size: XXL', Infinity],
];

const TRANSLATIONS = 'area: translations';

function isTranslatedLocale(path) {
  return /^locales\/(?!en-US\/)[^/]+\//.test(path);
}

function skipped(path, translationsOnly) {
  return (
    /(^|\/)(Cargo|flake)\.lock$/.test(path) ||
    (!translationsOnly && isTranslatedLocale(path)) ||
    path.startsWith('site/vendor/')
  );
}

module.exports = async ({ github, context }) => {
  const repo = context.repo;
  const number = context.payload.pull_request.number;

  const files = await github.paginate(github.rest.pulls.listFiles, { ...repo, pull_number: number, per_page: 100 });
  // Match the translations-only rule in labeler.yml, including edits to the guide.
  const translationsOnly = files.length > 0 && files.every(({ filename }) =>
    isTranslatedLocale(filename) || filename === 'TRANSLATING.md'
  );
  const lines = files
    .filter(({ filename }) => !skipped(filename, translationsOnly))
    .reduce((sum, { additions, deletions }) => sum + additions + deletions, 0);
  const [wanted] = SIZES.find(([, maximum]) => lines <= maximum);

  const issue = { ...repo, issue_number: number };
  const { data: labels } = await github.rest.issues.listLabelsOnIssue({ ...issue, per_page: 100 });
  const current = new Set(labels.map(({ name }) => name));
  // The labeler preserves manual area labels. Translations must stop matching when code is added.
  if (!translationsOnly && current.has(TRANSLATIONS)) {
    await github.rest.issues.removeLabel({ ...issue, name: TRANSLATIONS });
  }
  for (const [name] of SIZES) {
    if (name !== wanted && current.has(name)) {
      await github.rest.issues.removeLabel({ ...issue, name });
    }
  }
  if (!current.has(wanted)) {
    await github.rest.issues.addLabels({ ...issue, labels: [wanted] });
  }
};
