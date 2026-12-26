//! Settings: Auto-apply plugin — Lane A (temporary bridge).
//! TEMPORARY: replace with native Rune element when available.
//! CommonJS (require/module.exports), not ESM.

const { ctx } = require('rune-plugin-spec');

ctx.AddSettingsPage({
  id: 'settings-auto-apply',
  label: 'Auto-apply',
  fields: [
    { id: 'auto_apply_updates', label: 'Auto-apply updates', type: 'boolean', default: false },
    { id: 'require_per_app_consent', label: 'Require per-app consent', type: 'boolean', default: true },
  ],
  onChange: (data) => {
    ctx.CallHost('appwatch.settings.auto_apply', data);
  },
});

ctx.AddCommand({
  id: 'appwatch.settings-auto-apply',
  label: 'Auto-apply settings',
  onRun: () => {
    ctx.OpenSettingsPage('settings-auto-apply');
  },
});