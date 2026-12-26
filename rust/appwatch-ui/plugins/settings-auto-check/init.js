//! Settings: Auto-check plugin — Lane A (temporary bridge).
//! TEMPORARY: replace with native Rune element when available.
//! CommonJS (require/module.exports), not ESM.

const { ctx } = require('rune-plugin-spec');

ctx.AddSettingsPage({
  id: 'settings-auto-check',
  label: 'Auto-check',
  fields: [
    { id: 'auto_check_enabled', label: 'Auto-check for updates', type: 'boolean', default: true },
    { id: 'check_interval_hours', label: 'Check interval (hours)', type: 'number', default: 6 },
  ],
  onChange: (data) => {
    ctx.CallHost('appwatch.settings.auto_check', data);
  },
});

ctx.AddCommand({
  id: 'appwatch.settings-auto-check',
  label: 'Auto-check settings',
  onRun: () => {
    ctx.OpenSettingsPage('settings-auto-check');
  },
});