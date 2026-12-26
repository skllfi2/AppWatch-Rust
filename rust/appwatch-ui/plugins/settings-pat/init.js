//! Settings: GitHub PAT plugin — Lane A (temporary bridge).
//! TEMPORARY: replace with native Rune element when available.
//! CommonJS (require/module.exports), not ESM.

const { ctx } = require('rune-plugin-spec');

ctx.AddSettingsPage({
  id: 'settings-pat',
  label: 'GitHub PAT',
  fields: [
    { id: 'github_token', label: 'GitHub Personal Access Token', type: 'password', required: false },
    { id: 'show_token', label: 'Show token', type: 'boolean', default: false },
  ],
  onChange: (data) => {
    ctx.CallHost('appwatch.settings.github_pat', data);
  },
});

ctx.AddCommand({
  id: 'appwatch.settings-pat',
  label: 'GitHub PAT settings',
  onRun: () => {
    ctx.OpenSettingsPage('settings-pat');
  },
});